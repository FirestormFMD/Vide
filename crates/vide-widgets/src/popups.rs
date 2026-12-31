//! Dropdowns, menus, context menus, tooltips and dialogs.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use vide_core::{
    AnyElement, Cx, Event, IntoElement, Key, OverlayId, Role, Signal, column, component, row, stack,
};
use vide_scene::Point;

use crate::button::button;
use crate::text::text;

/// One command in a menu.
#[derive(Clone)]
pub struct MenuItem {
    /// Text shown in the menu.
    pub label: String,
    action: Rc<RefCell<dyn FnMut()>>,
}

impl std::fmt::Debug for MenuItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("MenuItem").field(&self.label).finish()
    }
}

impl MenuItem {
    /// Creates a menu item that runs `action` when chosen.
    pub fn new(label: impl Into<String>, action: impl FnMut() + 'static) -> Self {
        Self {
            label: label.into(),
            action: Rc::new(RefCell::new(action)),
        }
    }
}

fn menu_panel(items: Vec<MenuItem>, close: Rc<dyn Fn()>) -> AnyElement {
    column()
        .padding(6)
        .gap(2)
        .min_width(160)
        .background(move || Cx::current().theme().colors.surface)
        .radius(move || Cx::current().theme().radii.md)
        .border(1.0, move || Cx::current().theme().colors.line)
        .role(Role::Menu)
        .children(items.into_iter().enumerate().map(move |(i, item)| {
            let action = item.action.clone();
            let close = close.clone();
            let item = row()
                .padding(vide_core::Insets::xy(10.0, 6.0))
                .radius(move || Cx::current().theme().radii.sm)
                .hover_background(move || Cx::current().theme().colors.raised_hover)
                .focusable(true)
                .role(Role::MenuItem)
                .label(item.label.clone())
                .on_click(move |_| {
                    (action.borrow_mut())();
                    close();
                })
                .child(text(item.label));
            if i == 0 { item.autofocus() } else { item }
        }))
        .into_element()
}

fn open_menu(cx: &Cx, at: Point, items: Vec<MenuItem>) -> Option<OverlayId> {
    let slot = Rc::new(RefCell::new(None::<OverlayId>));
    let closer = slot.clone();
    let id = cx.overlay(move |_| {
        let close: Rc<dyn Fn()> = Rc::new({
            let close_slot = closer.clone();
            move || {
                if let Some(id) = close_slot.borrow_mut().take() {
                    id.close();
                }
            }
        });
        let close_click = close.clone();
        let close_key = close.clone();
        stack()
            .fill()
            .on_click(move |_| close_click())
            .on_event(move |cx, event| {
                if let Event::KeyDown(k) = event
                    && k.key == Key::Escape
                {
                    close_key();
                    cx.stop_propagation();
                }
            })
            .child(column().absolute(at).child(menu_panel(items, close)))
    });
    *slot.borrow_mut() = id;
    id
}

/// A button that opens a menu of commands.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{menu, MenuItem};
///
/// let mut ui = TestUi::new(|_| {
///     menu("File", vec![MenuItem::new("New", || {})])
/// });
/// assert!(ui.exists("File"));
/// ```
pub fn menu(label: impl Into<String>, items: Vec<MenuItem>) -> AnyElement {
    let label = label.into();
    component(move |cx| {
        let open = cx.signal(false);
        let at = cx.signal(Point::new(8.0, 40.0));
        let items = items.clone();
        button(label.clone())
            .on_event(move |_, event| {
                if let Event::PointerDown(p) = event {
                    at.set(Point::new(p.window_position.x, p.window_position.y + 4.0));
                }
            })
            .on_click(move |_| {
                if open.get() {
                    open.set(false);
                    return;
                }
                open.set(true);
                let _ = open_menu(&Cx::current(), at.get(), items.clone());
            })
    })
}

/// A drop-down that picks one value from a list.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::dropdown;
///
/// let mut ui = TestUi::new(|cx| {
///     let theme = cx.signal("Dark");
///     dropdown(theme, ["Light", "Dark"])
/// });
/// assert!(ui.exists("Dark"));
/// ```
pub fn dropdown<T>(selected: Signal<T>, options: impl IntoIterator<Item = T>) -> AnyElement
where
    T: Clone + PartialEq + ToString + 'static,
{
    let options: Vec<T> = options.into_iter().collect();
    component(move |_cx| {
        let options = options.clone();
        let at = Rc::new(RefCell::new(Point::new(24.0, 48.0)));
        let at_down = at.clone();
        button(move || selected.get().to_string())
            .role(Role::ComboBox)
            .on_event(move |_, event| {
                if let Event::PointerDown(p) = event {
                    *at_down.borrow_mut() =
                        Point::new(p.window_position.x, p.window_position.y + 4.0);
                }
            })
            .on_click(move |_| {
                let items = options
                    .iter()
                    .cloned()
                    .map(|option| {
                        let label = option.to_string();
                        MenuItem::new(label, move || selected.set(option.clone()))
                    })
                    .collect();
                let _ = open_menu(&Cx::current(), *at.borrow(), items);
            })
    })
}

/// Wraps `child` so a secondary click opens `items`.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{context_menu, text, MenuItem};
///
/// let mut ui = TestUi::new(|_| {
///     context_menu(text("Panel"), vec![MenuItem::new("Rename", || {})])
/// });
/// assert!(ui.exists("Panel"));
/// ```
pub fn context_menu(child: impl IntoElement, items: Vec<MenuItem>) -> AnyElement {
    let child = child.into_element();
    component(move |_cx| {
        let items = items.clone();
        column().child(child).on_event(move |cx, event| {
            if let Event::PointerDown(p) = event
                && p.button == vide_core::PointerButton::Secondary
            {
                let _ = open_menu(&Cx::current(), p.window_position, items.clone());
                cx.stop_propagation();
            }
        })
    })
}

/// Shows `tip` while the pointer rests on `child`.
///
/// The tip appears after a short delay and is drawn in the overlay layer, so
/// it is not clipped by scrolling parents.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{button, tooltip};
///
/// let mut ui = TestUi::new(|_| tooltip(button("Save"), "Write the file"));
/// assert!(ui.exists("Save"));
/// ```
pub fn tooltip(child: impl IntoElement, tip: impl Into<String>) -> AnyElement {
    let child = child.into_element();
    let tip = tip.into();
    component(move |cx| {
        let hovering = cx.signal(false);
        let ready = cx.signal(false);
        let at = cx.signal(Point::ZERO);
        let slot = cx.signal(None::<OverlayId>);
        let tip_text = tip.clone();
        cx.effect(move || {
            if hovering.get() && ready.get() {
                if slot.get().is_some_and(OverlayId::is_open) {
                    return;
                }
                let tip_text = tip_text.clone();
                let pos = at.get();
                let id = Cx::current().overlay(move |_| {
                    stack().fill().passthrough().child(
                        text(tip_text)
                            .absolute(pos)
                            .padding(6)
                            .background(move || Cx::current().theme().colors.raised)
                            .radius(move || Cx::current().theme().radii.sm)
                            .role(Role::Tooltip),
                    )
                });
                slot.set(id);
            } else if let Some(id) = slot.get() {
                id.close();
                slot.set(None);
            }
        });
        column()
            .on_hover(move |over| {
                hovering.set(over);
                if over {
                    Cx::current().after(Duration::from_millis(400), move || {
                        if hovering.get() {
                            ready.set(true);
                        }
                    });
                } else {
                    ready.set(false);
                }
            })
            .on_event(move |_, event| {
                if let Event::PointerMove(p) | Event::PointerDown(p) = event {
                    at.set(Point::new(
                        p.window_position.x + 12.0,
                        p.window_position.y + 16.0,
                    ));
                }
            })
            .child(child)
    })
}

/// A modal dialog shown while `open` is true.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{button, dialog, text};
///
/// let mut ui = TestUi::new(|cx| {
///     let open = cx.signal(false);
///     column()
///         .child(button("Open").on_click(move |_| open.set(true)))
///         .child(dialog(open, "Confirm", |_| text("Continue?")))
/// });
/// ui.click("Open");
/// assert!(ui.exists("Confirm"));
/// ```
pub fn dialog<E: IntoElement + 'static>(
    open: Signal<bool>,
    title: impl Into<String>,
    body: impl Fn(Cx) -> E + 'static,
) -> AnyElement {
    let title = title.into();
    let body = Rc::new(body);
    component(move |cx| {
        let slot = cx.signal(None::<OverlayId>);
        cx.effect({
            let title = title.clone();
            let body = body.clone();
            move || {
                if open.get() {
                    if slot.get().is_some_and(OverlayId::is_open) {
                        return;
                    }
                    let title = title.clone();
                    let body = body.clone();
                    let id =
                        Cx::current().overlay(move |cx| {
                            let body = body.clone();
                            stack()
                                .fill()
                                .modal()
                                .background(move || Cx::current().theme().colors.scrim)
                                .center()
                                .role(Role::Dialog)
                                .label(title.clone())
                                .on_click(move |_| open.set(false))
                                .child(
                                    column()
                                        .width(360)
                                        .padding(20)
                                        .gap(12)
                                        .background(move || Cx::current().theme().colors.surface)
                                        .radius(move || Cx::current().theme().radii.lg)
                                        .on_click(|_| {})
                                        .on_event(|cx, _| cx.stop_propagation())
                                        .child(text(title.clone()).bold().font_size(18))
                                        .child(body(cx))
                                        .child(row().justify(vide_core::Justify::End).child(
                                            button("Close").on_click(move |_| open.set(false)),
                                        )),
                                )
                        });
                    slot.set(id);
                } else if let Some(id) = slot.get() {
                    id.close();
                    slot.set(None);
                }
            }
        });
        vide_core::empty()
    })
}
