//! Common controls that sit beside the original widget set: trees, dates,
//! toasts, spinners, breadcrumbs, accordions, banners and combo boxes.

use vide_core::{
    AnyElement, Cx, Event, IntoElement, OverlayId, Role, Signal, column, component, row, show,
};
use vide_scene::Color;

use crate::button::{ButtonExt, button};
use crate::field::{TextFieldExt, text_field};
use crate::text::text;

/// One node in a [`tree_view`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    /// Stable identifier.
    pub id: String,
    /// Visible label.
    pub label: String,
    /// Child nodes.
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// Creates a leaf node.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Adds children.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// A hierarchical tree. `selected` holds the chosen node id.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{TreeNode, tree_view};
///
/// let mut ui = TestUi::new(|cx| {
///     let selected = cx.signal(None);
///     tree_view(
///         vec![TreeNode::new("src", "src").children([TreeNode::new("main", "main.rs")])],
///         selected,
///     )
/// });
/// ui.click("src");
/// assert!(ui.exists("main.rs"));
/// ```
pub fn tree_view(nodes: Vec<TreeNode>, selected: Signal<Option<String>>) -> AnyElement {
    component(move |cx| {
        let expanded = cx.signal(std::collections::HashSet::<String>::new());
        column()
            .role(Role::Tree)
            .label("Tree")
            .gap(2)
            .child(tree_nodes(nodes.clone(), selected, expanded, 0))
    })
}

fn tree_nodes(
    nodes: Vec<TreeNode>,
    selected: Signal<Option<String>>,
    expanded: Signal<std::collections::HashSet<String>>,
    depth: u32,
) -> AnyElement {
    column()
        .gap(2)
        .children(nodes.into_iter().map(move |node| {
            let id = node.id.clone();
            let label = node.label.clone();
            let children = node.children.clone();
            let has_children = !children.is_empty();
            let id_click = id.clone();
            let id_expand = id.clone();
            column()
                .child(
                    row()
                        .padding(vide_core::Insets {
                            left: 8.0 + depth as f32 * 14.0,
                            right: 8.0,
                            top: 4.0,
                            bottom: 4.0,
                        })
                        .gap(6)
                        .role(Role::TreeItem)
                        .label(label.clone())
                        .selected({
                            let id = id.clone();
                            move || selected.get().as_deref() == Some(id.as_str())
                        })
                        .background({
                            let id = id.clone();
                            move || {
                                if selected.get().as_deref() == Some(id.as_str()) {
                                    Cx::current().theme().colors.indicator().with_alpha(0.18)
                                } else {
                                    Color::TRANSPARENT
                                }
                            }
                        })
                        .on_click(move |_| {
                            selected.set(Some(id_click.clone()));
                            if has_children {
                                expanded.update(|set| {
                                    if !set.remove(&id_expand) {
                                        set.insert(id_expand.clone());
                                    }
                                });
                            }
                        })
                        .child(text(move || {
                            if has_children {
                                if expanded.get().contains(&id) {
                                    format!("▾ {label}")
                                } else {
                                    format!("▸ {label}")
                                }
                            } else {
                                label.clone()
                            }
                        })),
                )
                .child(show(
                    {
                        let id = node.id.clone();
                        move || has_children && expanded.get().contains(&id)
                    },
                    move |_| tree_nodes(children.clone(), selected, expanded, depth + 1),
                ))
        }))
        .into_element()
}

/// A calendar date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    /// Year, such as 2027.
    pub year: i32,
    /// Month from 1 to 12.
    pub month: u8,
    /// Day from 1 to 31.
    pub day: u8,
}

impl Date {
    /// Creates a date, clamping month and day into range.
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        let month = month.clamp(1, 12);
        let day = day.clamp(1, days_in_month(year, month));
        Self { year, month, day }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A month grid that writes the chosen day into `value`.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{Date, date_picker};
///
/// let mut ui = TestUi::new(|cx| {
///     let value = cx.signal(Date::new(2027, 1, 1));
///     date_picker(value)
/// });
/// assert!(ui.exists("January 2027"));
/// ui.click("15");
/// ```
pub fn date_picker(value: Signal<Date>) -> AnyElement {
    component(move |cx| {
        let view = cx.signal(value.get());
        column()
            .gap(8)
            .role(Role::DatePicker)
            .label("Date")
            .child(
                row()
                    .gap(8)
                    .align(vide_core::Align::Center)
                    .child(button("Previous month").subtle().on_click(move |_| {
                        view.update(|d| *d = shift_month(*d, -1));
                    }))
                    .child(text(move || month_title(view.get())).bold())
                    .child(button("Next month").subtle().on_click(move |_| {
                        view.update(|d| *d = shift_month(*d, 1));
                    })),
            )
            .child(month_grid(value, view))
    })
}

fn month_grid(value: Signal<Date>, view: Signal<Date>) -> AnyElement {
    let days = move || {
        let current = view.get();
        let first = weekday(current.year, current.month, 1);
        let count = days_in_month(current.year, current.month);
        let mut cells = vec![0u8; first as usize];
        cells.extend(1..=count);
        while !cells.len().is_multiple_of(7) {
            cells.push(0);
        }
        cells
    };
    column()
        .gap(4)
        .child(
            row().children(
                ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
                    .into_iter()
                    .map(|d| text(d).font_size(12)),
            ),
        )
        .child(column().gap(4).child(vide_core::for_each(
            move || {
                days()
                    .chunks(7)
                    .map(|c| c.to_vec())
                    .enumerate()
                    .collect::<Vec<_>>()
            },
            |(i, _)| *i,
            move |_, week| {
                let week = week.get().1;
                row().gap(4).children(week.into_iter().map(move |day| {
                    if day == 0 {
                        text("").width(32).into_element()
                    } else {
                        button(day.to_string())
                            .subtle()
                            .selected(move || {
                                let current = value.get();
                                let shown = view.get();
                                current.year == shown.year
                                    && current.month == shown.month
                                    && current.day == day
                            })
                            .on_click(move |_| {
                                let shown = view.get();
                                value.set(Date::new(shown.year, shown.month, day));
                            })
                            .into_element()
                    }
                }))
            },
        )))
        .into_element()
}

fn month_title(date: Date) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!(
        "{} {}",
        MONTHS[(date.month as usize - 1).min(11)],
        date.year
    )
}

fn shift_month(date: Date, delta: i32) -> Date {
    let mut month = date.month as i32 + delta;
    let mut year = date.year;
    while month < 1 {
        month += 12;
        year -= 1;
    }
    while month > 12 {
        month -= 12;
        year += 1;
    }
    Date::new(year, month as u8, 1)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 30,
    }
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn weekday(year: i32, month: u8, day: u8) -> u8 {
    // Sakamoto's method, Sunday = 0.
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    let m = month as usize;
    if m < 3 {
        y -= 1;
    }
    ((y + y / 4 - y / 100 + y / 400 + t[m - 1] + day as i32).rem_euclid(7)) as u8
}

/// Shows a toast while `message` is `Some`.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::toast;
///
/// let mut ui = TestUi::new(|cx| {
///     let message = cx.signal(Some("Saved".into()));
///     toast(message)
/// });
/// assert!(ui.exists("Saved"));
/// ```
pub fn toast(message: Signal<Option<String>>) -> AnyElement {
    component(move |cx| {
        let slot = cx.signal(None::<OverlayId>);
        let overlay_cx = cx.clone();
        cx.effect(move || {
            if let Some(text) = message.get() {
                if slot.get().is_some_and(OverlayId::is_open) {
                    return;
                }
                slot.set(overlay_cx.overlay(move |_| {
                    column()
                        .padding(12)
                        .background(|| Cx::current().theme().colors.raised)
                        .radius(|| Cx::current().theme().radii.md)
                        .role(Role::Toast)
                        .label(text.clone())
                        .child(crate::text::text(text.clone()))
                }));
            } else if let Some(id) = slot.get() {
                id.close();
                slot.set(None);
            }
        });
        crate::text::text("")
    })
}

/// An indeterminate busy indicator.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::spinner;
///
/// let mut ui = TestUi::new(|_| spinner("Loading"));
/// assert!(ui.exists("Loading"));
/// ```
pub fn spinner(label: impl Into<String>) -> AnyElement {
    let label = label.into();
    component(move |cx| {
        let tick = cx.signal(0u8);
        cx.every(std::time::Duration::from_millis(120), move || {
            tick.update(|t| *t = (*t + 1) % 4);
        });
        row()
            .gap(8)
            .align(vide_core::Align::Center)
            .role(Role::Spinner)
            .label(label.clone())
            .child(text(move || match tick.get() {
                0 => "◐",
                1 => "◓",
                2 => "◑",
                _ => "◒",
            }))
            .child(text(label.clone()))
    })
}

/// A trail of locations. Clicking a crumb writes its index into `selected`.
pub fn breadcrumbs(items: Vec<String>, selected: Signal<usize>) -> AnyElement {
    row()
        .gap(6)
        .role(Role::Group)
        .label("Breadcrumbs")
        .children(items.into_iter().enumerate().flat_map(move |(i, item)| {
            let mut parts = Vec::new();
            if i > 0 {
                parts.push(text("/").into_element());
            }
            parts.push(
                button(item)
                    .subtle()
                    .selected(move || selected.get() == i)
                    .on_click(move |_| selected.set(i))
                    .into_element(),
            );
            parts
        }))
        .into_element()
}

/// A titled section that can collapse.
///
/// `build` runs each time the section opens, so the body is created only
/// while it is visible.
pub fn accordion(
    title: impl Into<String>,
    open: Signal<bool>,
    build: impl Fn() -> AnyElement + 'static,
) -> AnyElement {
    let title = title.into();
    column()
        .gap(6)
        .child(button(title).subtle().on_click(move |_| open.toggle()))
        .child(show(move || open.get(), move |_| build()))
        .into_element()
}

/// A full-width notice.
pub fn banner(message: impl Into<String>) -> AnyElement {
    let message = message.into();
    row()
        .padding(12)
        .background(|| Cx::current().theme().colors.raised)
        .role(Role::Group)
        .label(message.clone())
        .child(text(message))
        .into_element()
}

/// An editable combo box that filters `options` as the user types.
pub fn combo_box(value: Signal<String>, options: Vec<String>) -> AnyElement {
    component(move |cx| {
        let open = cx.signal(false);
        let options = options.clone();
        column()
            .gap(4)
            .child(
                text_field(value)
                    .placeholder("Type to filter")
                    .label("Combo box")
                    .on_event(move |_, event| {
                        if matches!(event, Event::FocusGained) {
                            open.set(true);
                        }
                    }),
            )
            .child(show(
                move || open.get(),
                move |_| {
                    let options = options.clone();
                    column().child(vide_core::for_each(
                        move || {
                            let query = value.get().to_lowercase();
                            options
                                .iter()
                                .filter(|option| {
                                    query.is_empty() || option.to_lowercase().contains(&query)
                                })
                                .cloned()
                                .collect::<Vec<_>>()
                        },
                        |option| option.clone(),
                        move |_, option| {
                            let label = option.get();
                            let chosen = label.clone();
                            button(label).subtle().on_click(move |_| {
                                value.set(chosen.clone());
                                open.set(false);
                            })
                        },
                    ))
                },
            ))
    })
}

/// Previous and next page controls. `page` is zero-based.
pub fn pagination(page: Signal<usize>, pages: usize) -> AnyElement {
    let pages = pages.max(1);
    row()
        .gap(8)
        .align(vide_core::Align::Center)
        .child(button("Previous").on_click(move |_| {
            page.update(|p| *p = p.saturating_sub(1));
        }))
        .child(text(move || format!("{} / {pages}", page.get() + 1)))
        .child(button("Next").on_click(move |_| {
            page.update(|p| *p = (*p + 1).min(pages - 1));
        }))
        .into_element()
}

/// A numeric field with step buttons.
pub fn number_field(value: Signal<f64>, step: f64) -> AnyElement {
    let step = if step == 0.0 { 1.0 } else { step };
    // The field edits a string that stays in sync with the number.
    component(move |cx| {
        let text = cx.signal(trim_float(value.get()));
        cx.effect(move || {
            let parsed = text.get().parse::<f64>().ok();
            if let Some(parsed) = parsed
                && (parsed - value.get()).abs() > f64::EPSILON
            {
                value.set(parsed);
            }
        });
        row()
            .gap(6)
            .child(text_field(text).label("Number"))
            .child(button("−").on_click(move |_| {
                value.update(|v| *v -= step);
                text.set(trim_float(value.get()));
            }))
            .child(button("+").on_click(move |_| {
                value.update(|v| *v += step);
                text.set(trim_float(value.get()));
            }))
    })
}

fn trim_float(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// Forwards files dropped on the window to `on_drop`.
///
/// Drop the files anywhere on the window; the handler runs when the drop
/// lands.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{drop_target, text};
///
/// let mut ui = TestUi::new(|cx| {
///     let count = cx.signal(0usize);
///     drop_target(text(move || format!("{} files", count.get())), move |files| {
///         count.set(files.len());
///     })
/// });
/// assert!(ui.exists("0 files"));
/// ```
pub fn drop_target(
    child: impl IntoElement,
    mut on_drop: impl FnMut(Vec<std::path::PathBuf>) + 'static,
) -> AnyElement {
    column()
        .fill()
        .on_event(move |_, event| {
            if let Event::FilesDropped(paths) = event {
                on_drop(paths.clone());
            }
        })
        .child(child)
        .into_element()
}
