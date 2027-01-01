//! Dropdowns, menus, context menus, tooltips and dialogs.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use vide_core::{
    AnyElement, Cx, Event, Handle, IntoElement, Key, OverlayId, Role, Signal, column, component,
    row, stack,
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
    enabled: bool,
    separator: bool,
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
            enabled: true,
            separator: false,
        }
    }

    /// Creates a disabled command that cannot be chosen.
    pub fn disabled(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            action: Rc::new(RefCell::new(|| {})),
            enabled: false,
            separator: false,
        }
    }

    /// Creates a horizontal rule between groups of commands.
    pub fn separator() -> Self {
        Self {
            label: String::new(),
            action: Rc::new(RefCell::new(|| {})),
            enabled: false,
            separator: true,
        }
    }
}

fn menu_panel(items: Vec<MenuItem>, close: Rc<dyn Fn()>) -> AnyElement {
    let handles: Vec<Handle> = items.iter().map(|_| Handle::new()).collect();
    let focusable: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| !item.separator && item.enabled)
        .map(|(i, _)| i)
        .collect();
    let first = focusable.first().copied();
    let key_handles = handles.clone();
    let key_focusable = focusable.clone();
    let mut children = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        if item.separator {
            children.push(
                column()
                    .height(1)
                    .margin(vide_core::Insets::xy(4.0, 4.0))
                    .background(|| Cx::current().theme().colors.line)
                    .into_element(),
            );
            continue;
        }
        let action = item.action.clone();
        let close = close.clone();
        let enabled = item.enabled;
        let mut row = row()
            .padding(vide_core::Insets::xy(10.0, 6.0))
            .radius(move || Cx::current().theme().radii.sm)
            .hover_background(move || {
                if enabled {
                    Cx::current().theme().colors.raised_hover
                } else {
                    vide_scene::Color::TRANSPARENT
                }
            })
            .focusable(enabled)
            .enabled(enabled)
            .role(Role::MenuItem)
            .label(item.label.clone())
            .handle(&handles[i])
            .child(text(item.label).color(move || {
                let colors = Cx::current().theme().colors;
                if enabled { colors.text } else { colors.muted }
            }));
        if enabled {
            row = row.on_click(move |_| {
                (action.borrow_mut())();
                close();
            });
        }
        if first == Some(i) {
            row = row.autofocus();
        }
        children.push(row.into_element());
    }

    column()
        .padding(6)
        .gap(2)
        .min_width(160)
        .background(move || Cx::current().theme().colors.surface)
        .radius(move || Cx::current().theme().radii.md)
        .border(1.0, move || Cx::current().theme().colors.line)
        .role(Role::Menu)
        .on_click(|_| {})
        .on_event(move |cx, event| {
            if matches!(event, Event::Click(_) | Event::PointerDown(_)) {
                cx.stop_propagation();
                return;
            }
            let Event::KeyDown(k) = event else {
                return;
            };
            if key_focusable.is_empty() {
                return;
            }
            let current = key_handles.iter().position(Handle::is_focused);
            let next = match k.key {
                Key::Down => Some(
                    match current.and_then(|i| key_focusable.iter().position(|&j| j == i)) {
                        Some(at) => key_focusable[(at + 1) % key_focusable.len()],
                        None => key_focusable[0],
                    },
                ),
                Key::Up => Some(
                    match current.and_then(|i| key_focusable.iter().position(|&j| j == i)) {
                        Some(at) => {
                            key_focusable[(at + key_focusable.len() - 1) % key_focusable.len()]
                        }
                        None => *key_focusable.last().unwrap(),
                    },
                ),
                Key::Home => Some(key_focusable[0]),
                Key::End => Some(*key_focusable.last().unwrap()),
                _ => None,
            };
            if let Some(index) = next {
                key_handles[index].focus();
                cx.stop_propagation();
                cx.prevent_default();
            }
        })
        .children(children)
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
            .role(Role::Group)
            .label("Dismiss menu")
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

fn toggle_menu(slot: Signal<Option<OverlayId>>, bounds: vide_scene::Rect, items: Vec<MenuItem>) {
    if slot.get().is_some_and(OverlayId::is_open) {
        if let Some(id) = slot.get() {
            id.close();
        }
        slot.set(None);
        return;
    }
    let at = Point::new(bounds.x, bounds.bottom() + 2.0);
    slot.set(open_menu(&Cx::current(), at, items));
}

/// A button that opens a menu of commands.
///
/// Up, Down, Home and End move between items. Escape or a second click on
/// the button closes the menu.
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
        let slot = cx.signal(None::<vide_core::OverlayId>);
        let items = items.clone();
        button(label.clone()).on_event(move |event_cx, event| {
            if !matches!(event, Event::Click(_)) {
                return;
            }
            toggle_menu(slot, event_cx.bounds(), items.clone());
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
    component(move |cx| {
        let slot = cx.signal(None::<OverlayId>);
        let options = options.clone();
        button(move || selected.get().to_string())
            .role(Role::ComboBox)
            .on_event(move |event_cx, event| {
                if !matches!(event, Event::Click(_)) {
                    return;
                }
                let items = options
                    .iter()
                    .cloned()
                    .map(|option| {
                        let label = option.to_string();
                        MenuItem::new(label, move || selected.set(option.clone()))
                    })
                    .collect();
                toggle_menu(slot, event_cx.bounds(), items);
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
                    let id = Cx::current().overlay(move |cx| {
                        let body = body.clone();
                        stack()
                            .fill()
                            .modal()
                            .background(move || Cx::current().theme().colors.scrim)
                            .center()
                            .role(Role::Dialog)
                            .label(title.clone())
                            .on_click(move |_| open.set(false))
                            .on_event(move |cx, event| {
                                if let Event::KeyDown(k) = event
                                    && k.key == Key::Escape
                                {
                                    open.set(false);
                                    cx.stop_propagation();
                                }
                            })
                            .child(
                                column()
                                    .width(360)
                                    .padding(20)
                                    .gap(12)
                                    .background(move || Cx::current().theme().colors.surface)
                                    .radius(move || Cx::current().theme().radii.lg)
                                    .role(Role::Group)
                                    .label(title.clone())
                                    .on_click(|_| {})
                                    .on_event(|cx, event| {
                                        if matches!(event, Event::Click(_) | Event::PointerDown(_))
                                        {
                                            cx.stop_propagation();
                                        }
                                    })
                                    .child(text(title.clone()).bold().font_size(18))
                                    .child(body(cx))
                                    .child(
                                        row().justify(vide_core::Justify::End).child(
                                            button("Close")
                                                .autofocus()
                                                .on_click(move |_| open.set(false)),
                                        ),
                                    ),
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
