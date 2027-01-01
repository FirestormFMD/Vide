//! Structural widgets for application shells: cards, toolbars and menus.

use vide_core::{AnyElement, Element, Insets, IntoElement, Length, Role, column, row, spacer};
use vide_scene::{Color, Rect, Shadow};

use crate::popups::{MenuItem, menu};
use crate::text::text;

/// A horizontal rule.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::separator;
///
/// let line = separator();
/// ```
pub fn separator() -> Element {
    column()
        .height(1)
        .width(Length::Fill)
        .background(|| vide_core::Cx::current().theme().colors.line)
}

/// A small status label.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::badge;
///
/// let tag = badge("Beta");
/// ```
pub fn badge(label: impl Into<String>) -> Element {
    row()
        .padding(Insets::xy(8.0, 2.0))
        .radius(|| vide_core::Cx::current().theme().radii.sm)
        .background(|| vide_core::Cx::current().theme().colors.raised)
        .child(text(label.into()).font_size(12))
}

/// A padded surface used to group related content.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{card, text};
///
/// let panel = card(text("Notes"));
/// ```
pub fn card(child: impl IntoElement) -> Element {
    column()
        .padding(16)
        .gap(8)
        .background(|| vide_core::Cx::current().theme().colors.surface)
        .radius(|| vide_core::Cx::current().theme().radii.lg)
        .border(1.0, || vide_core::Cx::current().theme().colors.line)
        .shadow(Shadow::drop(
            Rect::new(0.0, 0.0, 0.0, 0.0),
            Color::BLACK.with_alpha(0.28),
        ))
        .child(child)
}

/// A titled frame around a group of controls.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{group_box, text};
///
/// let group = group_box("Account", text("Signed in"));
/// ```
pub fn group_box(title: impl Into<String>, child: impl IntoElement) -> AnyElement {
    let title = title.into();
    column()
        .padding(12)
        .gap(8)
        .border(1.0, || vide_core::Cx::current().theme().colors.line)
        .radius(|| vide_core::Cx::current().theme().radii.md)
        .role(Role::Group)
        .label(title.clone())
        .child(text(title).bold())
        .child(child)
        .into_element()
}

/// A row of commands, typically placed under a menu bar.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{button, toolbar};
///
/// let bar = toolbar([button("New").into_any(), button("Open").into_any()]);
/// ```
pub fn toolbar(children: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    row()
        .padding(Insets::xy(8.0, 6.0))
        .gap(6)
        .align(vide_core::Align::Center)
        .background(|| vide_core::Cx::current().theme().colors.surface)
        .role(Role::Group)
        .label("Toolbar")
        .children(children)
        .into_element()
}

/// A strip of menus along the top of a window.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{MenuItem, menu_bar};
///
/// let bar = menu_bar([("File", vec![MenuItem::new("New", || {})])]);
/// ```
pub fn menu_bar(menus: impl IntoIterator<Item = (&'static str, Vec<MenuItem>)>) -> AnyElement {
    row()
        .padding(Insets::xy(6.0, 4.0))
        .gap(2)
        .align(vide_core::Align::Center)
        .background(|| vide_core::Cx::current().theme().colors.surface)
        .role(Role::Group)
        .label("Menu bar")
        .children(
            menus
                .into_iter()
                .map(|(label, items)| menu(label, items).into_element()),
        )
        .into_element()
}

/// A status strip along the bottom of a window.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{status_bar, text};
///
/// let bar = status_bar(text("Ready"));
/// ```
pub fn status_bar(child: impl IntoElement) -> AnyElement {
    row()
        .padding(Insets::xy(12.0, 6.0))
        .gap(12)
        .align(vide_core::Align::Center)
        .background(|| vide_core::Cx::current().theme().colors.surface)
        .border(1.0, || vide_core::Cx::current().theme().colors.line)
        .role(Role::Group)
        .label("Status")
        .child(child)
        .child(spacer())
        .into_element()
}
