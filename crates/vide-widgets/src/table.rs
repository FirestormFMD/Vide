//! Data tables with sorting and selection.

use std::cmp::Ordering;

use vide_core::{
    AnyElement, Cursor, Event, IntoElement, Key, Role, Signal, column, component, for_each, row,
};

use crate::text::text;

/// One column in a [`table`].
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    /// Header label.
    pub title: String,
    /// Preferred width in logical pixels. `0` shares leftover space.
    pub width: f32,
}

impl TableColumn {
    /// Creates a column with a flexible width.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 0.0,
        }
    }

    /// Sets a preferred width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(0.0);
        self
    }
}

/// How a table is sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableSort {
    /// Column index.
    pub column: usize,
    /// `true` for descending order.
    pub descending: bool,
}

/// A table of string cells.
///
/// Click a header to sort. Click a row or use Up and Down to change the
/// selection. The body scrolls when there are more rows than fit.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{TableColumn, table};
///
/// let mut ui = TestUi::new(|cx| {
///     let rows = cx.signal(vec![
///         vec!["Ada".into(), "36".into()],
///         vec!["Grace".into(), "85".into()],
///     ]);
///     let selected = cx.signal(None);
///     table(
///         rows,
///         vec![TableColumn::new("Name"), TableColumn::new("Age")],
///         selected,
///     )
/// });
/// assert!(ui.exists("Ada"));
/// ui.click("Ada");
/// assert!(ui.exists("Grace"));
/// ```
pub fn table(
    rows: Signal<Vec<Vec<String>>>,
    columns: Vec<TableColumn>,
    selected: Signal<Option<usize>>,
) -> AnyElement {
    component(move |cx| {
        let sort = cx.signal(None::<TableSort>);
        let columns = columns.clone();
        let headers = columns.clone();
        let body_columns = columns.clone();
        column()
            .fill()
            .role(Role::Table)
            .label("Table")
            .focusable(true)
            .on_event(move |_, event| {
                let Event::KeyDown(key) = event else {
                    return;
                };
                let len = sorted_rows(rows, sort).len();
                if len == 0 {
                    return;
                }
                match key.key {
                    Key::Down => {
                        let next = selected.get().map_or(0, |i| (i + 1).min(len - 1));
                        selected.set(Some(next));
                    }
                    Key::Up => {
                        let next = selected.get().map_or(0, |i| i.saturating_sub(1));
                        selected.set(Some(next));
                    }
                    Key::Home => selected.set(Some(0)),
                    Key::End => selected.set(Some(len - 1)),
                    _ => {}
                }
            })
            .child(header_row(headers, sort, rows))
            .child(crate::layout::scroll_view(body(
                rows,
                body_columns,
                selected,
                sort,
            )))
    })
}

fn header_row(
    columns: Vec<TableColumn>,
    sort: Signal<Option<TableSort>>,
    rows: Signal<Vec<Vec<String>>>,
) -> impl IntoElement {
    let _ = rows;
    row()
        .role(Role::TableRow)
        .background(|| vide_core::Cx::current().theme().colors.raised)
        .children(columns.into_iter().enumerate().map(move |(index, column)| {
            let title = column.title.clone();
            let mut cell = row()
                .padding(vide_core::Insets::xy(10.0, 8.0))
                .cursor(Cursor::Pointer)
                .role(Role::ColumnHeader)
                .on_click(move |_| {
                    sort.update(|current| {
                        *current = Some(match *current {
                            Some(TableSort { column, descending }) if column == index => {
                                TableSort {
                                    column: index,
                                    descending: !descending,
                                }
                            }
                            _ => TableSort {
                                column: index,
                                descending: false,
                            },
                        });
                    });
                })
                .child(text(move || {
                    let marker = match sort.get() {
                        Some(TableSort {
                            column,
                            descending: false,
                        }) if column == index => " ↑",
                        Some(TableSort {
                            column,
                            descending: true,
                        }) if column == index => " ↓",
                        _ => "",
                    };
                    format!("{title}{marker}")
                }));
            if column.width > 0.0 {
                cell = cell.width(column.width);
            } else {
                cell = cell.grow(1);
            }
            cell
        }))
}

fn body(
    rows: Signal<Vec<Vec<String>>>,
    columns: Vec<TableColumn>,
    selected: Signal<Option<usize>>,
    sort: Signal<Option<TableSort>>,
) -> impl IntoElement {
    let items = move || {
        sorted_rows(rows, sort)
            .into_iter()
            .enumerate()
            .collect::<Vec<_>>()
    };
    column().child(for_each(
        items,
        |(index, _)| *index,
        move |_, item| {
            let (index, cells) = item.get();
            let columns = columns.clone();
            row()
                .role(Role::TableRow)
                .selected(move || selected.get() == Some(index))
                .background(move || {
                    if selected.get() == Some(index) {
                        vide_core::Cx::current()
                            .theme()
                            .colors
                            .accent
                            .with_alpha(0.18)
                    } else if index % 2 == 1 {
                        vide_core::Cx::current()
                            .theme()
                            .colors
                            .raised
                            .with_alpha(0.35)
                    } else {
                        vide_scene::Color::TRANSPARENT
                    }
                })
                .on_click(move |_| selected.set(Some(index)))
                .children(columns.into_iter().enumerate().map(move |(col, column)| {
                    let value = cells.get(col).cloned().unwrap_or_default();
                    let mut cell = row()
                        .padding(vide_core::Insets::xy(10.0, 6.0))
                        .role(Role::TableCell)
                        .child(text(value));
                    if column.width > 0.0 {
                        cell = cell.width(column.width);
                    } else {
                        cell = cell.grow(1);
                    }
                    cell
                }))
        },
    ))
}

fn sorted_rows(
    rows: Signal<Vec<Vec<String>>>,
    sort: Signal<Option<TableSort>>,
) -> Vec<Vec<String>> {
    let mut data = rows.get();
    if let Some(sort) = sort.get() {
        data.sort_by(|a, b| compare_cells(a.get(sort.column), b.get(sort.column), sort.descending));
    }
    data
}

fn compare_cells(a: Option<&String>, b: Option<&String>, descending: bool) -> Ordering {
    let left = a.map(String::as_str).unwrap_or("");
    let right = b.map(String::as_str).unwrap_or("");
    let order = match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => left.to_lowercase().cmp(&right.to_lowercase()),
    };
    if descending { order.reverse() } else { order }
}
