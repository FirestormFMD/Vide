//! Data tables with sorting and selection.

use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use vide_core::{
    Align, AnyElement, Container, Cursor, Cx, Element, Event, Handle, Insets, IntoElement,
    Invalidate, Justify, Key, LayoutCx, Length, Memo, PointerButton, Prop, Role, Signal, Widget,
    column, component, for_each, row, untracked,
};
use vide_scene::{Color, Point};
use vide_text::TextAlign;

use crate::text::{TextExt, text};

/// Default height of a row in logical pixels.
const ROW_HEIGHT: f32 = 32.0;
/// Rows mounted above and below the visible ones.
const OVERSCAN: usize = 4;
/// Tallest scroll content. Core layout clamps lengths at 100,000 pixels, so
/// longer tables map this range onto their real length.
const MAX_EXTENT: f64 = 100_000.0;
/// Most rows mounted at once, in case the table has unbounded height.
const MAX_MOUNTED: usize = 400;
/// Width of the strip at the right edge that drags the scrollbar.
const SCROLLBAR_GRIP: f32 = 10.0;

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
/// Click a header to sort. Click a row or use Up, Down, Page Up, Page Down,
/// Home and End to change the selection. `selected` holds the index of the
/// row in `rows`, whatever the sort order, so the same row stays selected
/// after sorting.
///
/// The body scrolls when there are more rows than fit. Only rows near the
/// visible area are built, so give the table a bounded height. Each row is
/// 32 pixels tall and long text ends with an ellipsis.
///
/// Plain numbers sort as numbers and before other text. Use [`data_table`]
/// to sort by other values, align columns or put widgets in cells.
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
    string_table(rows, columns, selected).into_element()
}

/// A table for documents: every row is built and long text wraps.
pub(crate) fn document_table(
    rows: Signal<Vec<Vec<String>>>,
    columns: Vec<TableColumn>,
    selected: Signal<Option<usize>>,
) -> AnyElement {
    let mut table = string_table(rows, columns, selected);
    table.wrap = true;
    table.into_element()
}

fn string_table(
    rows: Signal<Vec<Vec<String>>>,
    columns: Vec<TableColumn>,
    selected: Signal<Option<usize>>,
) -> DataTable<Vec<String>> {
    let columns = columns
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let mut column = DataColumn::new(c.title, move |r: &Vec<String>| {
                r.get(i).cloned().unwrap_or_default()
            })
            .width(c.width);
            column.order = Some(Rc::new(move |rows: &[Vec<String>], desc| {
                let keys = rows
                    .iter()
                    .map(|r| CellKey::parse(r.get(i).map_or("", String::as_str)))
                    .collect();
                order_by(keys, desc, CellKey::compare)
            }));
            column
        })
        .collect();
    data_table(rows, columns).selection(selected)
}

type TextFn<T> = Rc<dyn Fn(&T) -> String>;
type CellFn<T> = Rc<dyn Fn(&T) -> AnyElement>;
type OrderFn<T> = Rc<dyn Fn(&[T], bool) -> Vec<usize>>;

/// One column of a [`data_table`] over rows of type `T`.
///
/// ```
/// use vide_widgets::DataColumn;
///
/// struct Order {
///     customer: String,
///     cents: i64,
/// }
///
/// let columns = vec![
///     DataColumn::new("Customer", |o: &Order| o.customer.clone()),
///     DataColumn::number("Total", |o: &Order| o.cents as f64 / 100.0)
///         .format(|o| format!("${:.2}", o.cents as f64 / 100.0))
///         .width(120.0),
/// ];
/// assert_eq!(columns.len(), 2);
/// ```
pub struct DataColumn<T> {
    title: String,
    width: f32,
    grow: f32,
    align: TextAlign,
    tabular: bool,
    text: TextFn<T>,
    order: Option<OrderFn<T>>,
    cell: Option<CellFn<T>>,
}

impl<T> Clone for DataColumn<T> {
    fn clone(&self) -> Self {
        Self {
            title: self.title.clone(),
            width: self.width,
            grow: self.grow,
            align: self.align,
            tabular: self.tabular,
            text: self.text.clone(),
            order: self.order.clone(),
            cell: self.cell.clone(),
        }
    }
}

impl<T> fmt::Debug for DataColumn<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataColumn")
            .field("title", &self.title)
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

impl<T: 'static> DataColumn<T> {
    /// Creates a text column with a flexible width.
    ///
    /// `text` returns what a row shows. By default the column sorts that
    /// text without regard to case.
    pub fn new<S: Into<String>>(
        title: impl Into<String>,
        text: impl Fn(&T) -> S + 'static,
    ) -> Self {
        let text: TextFn<T> = Rc::new(move |r| text(r).into());
        let keys = text.clone();
        Self {
            title: title.into(),
            width: 0.0,
            grow: 1.0,
            align: TextAlign::Start,
            tabular: false,
            text,
            order: Some(Rc::new(move |rows: &[T], desc| {
                let keys = rows.iter().map(|r| keys(r).to_lowercase()).collect();
                order_by(keys, desc, Ord::cmp)
            })),
            cell: None,
        }
    }

    /// Creates a column of numbers.
    ///
    /// Numbers are right-aligned, use equal-width digits and sort by value.
    /// Use [`format`](Self::format) to change how they are written.
    pub fn number<N: Into<f64> + fmt::Display + Copy + 'static>(
        title: impl Into<String>,
        value: impl Fn(&T) -> N + 'static,
    ) -> Self {
        let value = Rc::new(value);
        let shown = value.clone();
        let mut column = Self::new(title, move |r| shown(r).to_string())
            .align(TextAlign::End)
            .tabular_numbers(true);
        column.order = Some(Rc::new(move |rows: &[T], desc| {
            let keys = rows.iter().map(|r| value(r).into()).collect();
            order_by(keys, desc, |a: &f64, b: &f64| a.total_cmp(b))
        }));
        column
    }

    /// Replaces the text shown in each cell and keeps the sort order.
    pub fn format<S: Into<String>>(mut self, text: impl Fn(&T) -> S + 'static) -> Self {
        self.text = Rc::new(move |r| text(r).into());
        self
    }

    /// Sets a fixed width in logical pixels. `0` shares leftover space.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(0.0);
        self
    }

    /// Sets this column's share of leftover space. Defaults to 1.
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share.max(0.0);
        self
    }

    /// Aligns the header and cells. [`TextAlign::End`] and
    /// [`TextAlign::Right`] align to the right. Defaults to the left.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Gives every digit in the column the same width. On by default for
    /// [`number`](Self::number) columns and off otherwise.
    pub fn tabular_numbers(mut self, on: bool) -> Self {
        self.tabular = on;
        self
    }

    /// Sorts by a value taken from each row, such as a timestamp or an
    /// amount, in place of the text shown.
    ///
    /// The value is computed once per row for each sort. Values that cannot
    /// be compared, such as `f64::NAN`, sort last.
    pub fn sort_by_key<K: PartialOrd + 'static>(mut self, key: impl Fn(&T) -> K + 'static) -> Self {
        self.order = Some(Rc::new(move |rows: &[T], desc| {
            let keys: Vec<(bool, K)> = rows
                .iter()
                .map(|r| {
                    let k = key(r);
                    (k.partial_cmp(&k).is_none(), k)
                })
                .collect();
            order_by(keys, desc, |a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
            })
        }));
        self
    }

    /// Sorts with a comparison of two rows in ascending order.
    ///
    /// The comparison must be consistent. [`sort_by_key`](Self::sort_by_key)
    /// is usually simpler and faster.
    pub fn sort_by(mut self, compare: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.order = Some(Rc::new(move |rows: &[T], desc| {
            let mut order: Vec<usize> = (0..rows.len()).collect();
            order.sort_by(|&a, &b| directed(compare(&rows[a], &rows[b]), desc));
            order
        }));
        self
    }

    /// Turns sorting by this column on or off. Defaults to `true`.
    pub fn sortable(mut self, on: bool) -> Self {
        if !on {
            self.order = None;
        } else if self.order.is_none() {
            let keys = self.text.clone();
            self = self.sort_by_key(move |r| keys(r).to_lowercase());
        }
        self
    }

    /// Builds the content of each cell from any widgets, such as an icon
    /// beside a label or colored text.
    ///
    /// Cells are built when their row scrolls into view and again when the
    /// rows change. Content is centered vertically and clipped to the cell.
    /// Sorting still uses the column's text or sort key. To keep
    /// equal-width digits in a custom cell, call
    /// [`TextExt::tabular_numbers`] on its text.
    pub fn cell<E: IntoElement>(mut self, build: impl Fn(&T) -> E + 'static) -> Self {
        self.cell = Some(Rc::new(move |r| build(r).into_element()));
        self
    }

    fn justify(&self) -> Justify {
        match self.align {
            TextAlign::End | TextAlign::Right => Justify::End,
            TextAlign::Center => Justify::Center,
            _ => Justify::Start,
        }
    }

    fn frame(&self, padding: Insets) -> Element<Container> {
        let cell = row()
            .padding(padding)
            .align(Align::Center)
            .justify(self.justify());
        if self.width > 0.0 {
            cell.width(self.width)
        } else {
            cell.grow(self.grow).min_width(0)
        }
    }
}

/// Where rows come from.
enum Source<T: 'static> {
    Signal(Signal<Vec<T>>),
    Memo(Memo<Vec<T>>),
}

impl<T> Clone for Source<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Source<T> {}

impl<T> Source<T> {
    fn with<R>(self, f: impl FnOnce(&[T]) -> R) -> R {
        match self {
            Self::Signal(s) => s.with(|v| f(v)),
            Self::Memo(m) => m.with(|v| f(v)),
        }
    }
}

/// Rows a [`data_table`] can show: a [`Signal`] or a [`Memo`] of a `Vec`.
pub struct TableRows<T: 'static>(Source<T>);

impl<T> fmt::Debug for TableRows<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TableRows")
    }
}

impl<T: 'static> From<Signal<Vec<T>>> for TableRows<T> {
    fn from(rows: Signal<Vec<T>>) -> Self {
        Self(Source::Signal(rows))
    }
}

impl<T: 'static> From<Memo<Vec<T>>> for TableRows<T> {
    fn from(rows: Memo<Vec<T>>) -> Self {
        Self(Source::Memo(rows))
    }
}

type FindFn<T> = Rc<dyn Fn(&[T]) -> Option<usize>>;
type SelectFn<T> = Rc<dyn Fn(usize, &T)>;

struct Selection<T> {
    /// Index of the selected row in the source.
    find: FindFn<T>,
    select: SelectFn<T>,
}

/// A table over rows of any type. Created by [`data_table`].
pub struct DataTable<T: 'static> {
    rows: Source<T>,
    columns: Vec<DataColumn<T>>,
    selection: Option<Selection<T>>,
    sort: Option<Signal<Option<TableSort>>>,
    row_height: f32,
    label: String,
    wrap: bool,
}

impl<T> fmt::Debug for DataTable<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataTable")
            .field("columns", &self.columns)
            .finish_non_exhaustive()
    }
}

/// A table over rows of any type, with typed sorting, aligned columns and
/// custom cells.
///
/// `rows` is a [`Signal`] or a [`Memo`] holding a `Vec`, so a memo can
/// filter the rows. Rows are borrowed in place and need not be `Clone`.
/// Only rows near the visible area are built, so give the table a bounded
/// height. The table fills its parent.
///
/// Click a header to sort. Once [`selection`](DataTable::selection) or
/// [`selection_by_key`](DataTable::selection_by_key) is set, clicking a row
/// or pressing Up, Down, Page Up, Page Down, Home or End selects one.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{DataColumn, data_table};
///
/// struct File {
///     id: u32,
///     name: &'static str,
///     bytes: u32,
/// }
///
/// let mut ui = TestUi::new(|cx| {
///     let files = cx.signal(vec![
///         File { id: 1, name: "movie.webm", bytes: 9_000_000 },
///         File { id: 2, name: "notes.txt", bytes: 1_200 },
///     ]);
///     let selected = cx.signal(None);
///     data_table(
///         files,
///         vec![
///             DataColumn::new("Name", |f: &File| f.name),
///             DataColumn::number("Size", |f: &File| f.bytes)
///                 .format(|f| format!("{} KB", f.bytes / 1000)),
///         ],
///     )
///     .selection_by_key(|f| f.id, selected)
/// });
/// ui.click("Size");
/// assert!(ui.get("notes.txt").bounds.y < ui.get("movie.webm").bounds.y);
/// ```
pub fn data_table<T: 'static>(
    rows: impl Into<TableRows<T>>,
    columns: Vec<DataColumn<T>>,
) -> DataTable<T> {
    DataTable {
        rows: rows.into().0,
        columns,
        selection: None,
        sort: None,
        row_height: ROW_HEIGHT,
        label: "Table".into(),
        wrap: false,
    }
}

impl<T: 'static> DataTable<T> {
    /// Lets the user select a row. `selected` holds its index in the rows,
    /// whatever the sort order.
    pub fn selection(mut self, selected: Signal<Option<usize>>) -> Self {
        self.selection = Some(Selection {
            find: Rc::new(move |rows| selected.get().filter(|&i| i < rows.len())),
            select: Rc::new(move |i, _| selected.set_if_changed(Some(i))),
        });
        self
    }

    /// Lets the user select a row and identifies it by `key`, such as an id.
    ///
    /// The selection follows the row through sorting, filtering and
    /// reloading. While no row has the selected key, nothing is highlighted
    /// and `selected` keeps its value.
    pub fn selection_by_key<K: PartialEq + Clone + 'static>(
        mut self,
        key: impl Fn(&T) -> K + 'static,
        selected: Signal<Option<K>>,
    ) -> Self {
        let key = Rc::new(key);
        let find = key.clone();
        self.selection = Some(Selection {
            find: Rc::new(move |rows| {
                let wanted = selected.get()?;
                rows.iter().position(|r| find(r) == wanted)
            }),
            select: Rc::new(move |_, r| selected.set_if_changed(Some(key(r)))),
        });
        self
    }

    /// Shares the sort order with the application, which can read it and
    /// set it. By default the table starts unsorted and keeps its own.
    pub fn sort(mut self, sort: Signal<Option<TableSort>>) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Sets the height of every row in logical pixels. Defaults to 32.
    pub fn row_height(mut self, height: f32) -> Self {
        if height.is_finite() {
            self.row_height = height.clamp(8.0, 1000.0);
        }
        self
    }

    /// Sets the accessible name of the table. Defaults to `"Table"`.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl<T: 'static> IntoElement for DataTable<T> {
    fn into_element(self) -> AnyElement {
        component(move |cx| self.build(cx))
    }
}

/// The order rows are shown in. Never equal, so every change rebuilds rows.
struct View {
    generation: u64,
    order: Vec<usize>,
    /// Position of each source row in `order`. Empty when unsorted.
    positions: Vec<usize>,
}

impl PartialEq for View {
    fn eq(&self, other: &Self) -> bool {
        self.generation == other.generation
    }
}

impl View {
    fn position(&self, index: usize) -> Option<usize> {
        if index >= self.order.len() {
            None
        } else if self.positions.is_empty() {
            Some(index)
        } else {
            Some(self.positions[index])
        }
    }
}

/// Mounted rows and the space above them.
#[derive(Clone, Copy, PartialEq)]
struct Window {
    first: usize,
    last: usize,
    top: f32,
}

/// Scroll state shared between the body widget and event handlers.
#[derive(Default)]
struct Scroll {
    /// Logical offset in pixels.
    offset: Cell<f64>,
    /// Offset the body widget last applied.
    applied: Cell<f32>,
    height: Cell<f64>,
    total: Cell<f64>,
}

impl Scroll {
    fn max(&self) -> f64 {
        (self.total.get() - self.height.get()).max(0.0)
    }

    fn extent(&self) -> f64 {
        self.total.get().min(MAX_EXTENT)
    }

    fn scaled(&self) -> bool {
        self.total.get() > MAX_EXTENT
    }

    fn ratio(&self) -> f64 {
        let range = self.extent() - self.height.get();
        if self.scaled() && range > 0.0 {
            self.max() / range
        } else {
            1.0
        }
    }

    fn set(&self, offset: f64) {
        self.offset.set(offset.clamp(0.0, self.max()));
    }
}

struct Body {
    scroll: Rc<Scroll>,
    window: Signal<Window>,
    row_height: f64,
    count: usize,
    /// Offset of the grab point inside the thumb while dragging.
    drag: Option<f64>,
}

impl Body {
    fn thumb(&self) -> (f64, f64) {
        let view = self.scroll.height.get();
        let extent = self.scroll.extent();
        let size = (view * view / extent.max(1.0)).clamp(16.0_f64.min(view), view);
        let max = self.scroll.max();
        let at = if max > 0.0 {
            (view - size) * (self.scroll.offset.get() / max)
        } else {
            0.0
        };
        (at, size)
    }

    fn drag_to(&self, y: f64, grab: f64) {
        let (_, size) = self.thumb();
        let track = (self.scroll.height.get() - size).max(1.0);
        self.scroll.set((y - grab) / track * self.scroll.max());
    }
}

impl Widget for Body {
    fn after_layout(&mut self, cx: &mut LayoutCx<'_>) {
        let s = &self.scroll;
        let height = f64::from(cx.content().height);
        s.height.set(height);
        s.total.set(self.count as f64 * self.row_height);
        let current = cx.scroll().y;
        if current != s.applied.get() {
            s.set(f64::from(current) * s.ratio());
        }
        s.set(s.offset.get());
        let offset = s.offset.get();
        let physical = (offset / s.ratio()) as f32;
        cx.set_scroll(Point::new(cx.scroll().x, physical));
        s.applied.set(physical);

        let first = ((offset / self.row_height).floor() as usize)
            .saturating_sub(OVERSCAN)
            .min(self.count);
        let shown = (height / self.row_height).ceil() as usize + 2 * OVERSCAN + 1;
        let last = (first + shown.min(MAX_MOUNTED)).min(self.count);
        let top = f64::from(physical) - (offset - first as f64 * self.row_height);
        self.window.set_if_changed(Window {
            first,
            last,
            top: top as f32,
        });
    }

    fn event(&mut self, cx: &mut vide_core::EventCx, event: &Event) {
        match event {
            Event::Wheel(w) if self.scroll.scaled() => {
                let before = self.scroll.offset.get();
                self.scroll.set(before + f64::from(w.delta.y));
                if self.scroll.offset.get() != before {
                    cx.prevent_default();
                    cx.request_layout();
                }
            }
            Event::PointerDown(p)
                if p.button == PointerButton::Primary
                    && self.scroll.max() > 0.0
                    && p.position.x >= cx.bounds().width - SCROLLBAR_GRIP =>
            {
                let (at, size) = self.thumb();
                let y = f64::from(p.position.y);
                let grab = if (at..at + size).contains(&y) {
                    y - at
                } else {
                    size / 2.0
                };
                self.drag = Some(grab);
                self.drag_to(y, grab);
                cx.capture_pointer();
                cx.stop_propagation();
                cx.request_layout();
            }
            Event::PointerMove(p) => {
                if let Some(grab) = self.drag {
                    self.drag_to(f64::from(p.position.y), grab);
                    cx.stop_propagation();
                    cx.request_layout();
                }
            }
            Event::PointerUp(_) => self.drag = None,
            _ => {}
        }
    }
}

impl<T: 'static> DataTable<T> {
    fn build(self, cx: Cx) -> Element<Container> {
        let Self {
            rows,
            columns,
            selection,
            sort,
            row_height,
            label,
            wrap,
        } = self;
        let sort = sort.unwrap_or_else(|| cx.signal(None));
        let columns = Rc::new(columns);
        let selection = Rc::new(selection);

        let generation = Cell::new(0u64);
        let sorters = columns.clone();
        let view = cx.memo(move || {
            generation.set(generation.get() + 1);
            let sort = sort.get();
            rows.with(|rows| {
                let sorter = sort.and_then(|s| {
                    let order = sorters.get(s.column)?.order.as_ref()?;
                    Some((order, s.descending))
                });
                let (order, positions) = match sorter {
                    Some((sorter, desc)) => {
                        let order = sorter(rows, desc);
                        let mut positions = vec![0; order.len()];
                        for (pos, &i) in order.iter().enumerate() {
                            positions[i] = pos;
                        }
                        (order, positions)
                    }
                    None => ((0..rows.len()).collect(), Vec::new()),
                };
                View {
                    generation: generation.get(),
                    order,
                    positions,
                }
            })
        });

        let finder = selection.clone();
        let chosen: Memo<Option<usize>> = cx.memo(move || {
            let selection = finder.as_ref().as_ref()?;
            rows.with(|rows| (selection.find)(rows))
        });

        let picker = selection.clone();
        let pick = Rc::new(move |index: usize| {
            if let Some(selection) = picker.as_ref() {
                untracked(|| {
                    rows.with(|rows| {
                        if let Some(r) = rows.get(index) {
                            (selection.select)(index, r);
                        }
                    });
                });
            }
        });

        let selectable = selection.is_some();
        let scroll = Rc::new(Scroll::default());
        let body_handle = Handle::<Body>::new();
        let height = f64::from(row_height);

        let keys_scroll = scroll.clone();
        let keys_handle = body_handle.clone();
        let keys_pick = pick.clone();
        let root = column()
            .fill()
            .role(Role::Table)
            .label(label)
            .focusable(true)
            .on_event(move |_, event| {
                let Event::KeyDown(key) = event else {
                    return;
                };
                if !selectable {
                    return;
                }
                let len = view.with(|v| v.order.len());
                if len == 0 {
                    return;
                }
                let at = chosen
                    .get_untracked()
                    .and_then(|i| view.with(|v| v.position(i)));
                let page = ((keys_scroll.height.get() / height) as usize)
                    .saturating_sub(1)
                    .max(1);
                let down = |n: usize| at.map_or(0, |i| (i + n).min(len - 1));
                let up = |n: usize| at.map_or(0, |i| i.saturating_sub(n));
                let next = match key.key {
                    Key::Down => down(1),
                    Key::Up => up(1),
                    Key::PageDown => down(page),
                    Key::PageUp => up(page),
                    Key::Home => 0,
                    Key::End => len - 1,
                    _ => return,
                };
                keys_pick(view.with(|v| v.order[next]));
                if !wrap {
                    let top = next as f64 * height;
                    let offset = keys_scroll.offset.get();
                    let visible = keys_scroll.height.get();
                    if top < offset {
                        keys_scroll.set(top);
                    } else if top + height > offset + visible {
                        keys_scroll.set(top + height - visible);
                    }
                    keys_handle.update(Invalidate::Layout, |_| {});
                }
            })
            .child(header_row(&columns, sort, wrap));

        let make_row = move |_: Cx, item: Signal<(u64, usize, usize)>| {
            let (_, pos, index) = item.get_untracked();
            let pick = pick.clone();
            let mut line = row()
                .role(Role::TableRow)
                .selected(move || chosen.get() == Some(index))
                .background(move || {
                    let colors = Cx::current().theme().colors;
                    if chosen.get() == Some(index) {
                        colors.indicator().with_alpha(0.18)
                    } else if pos % 2 == 1 {
                        colors.raised.with_alpha(0.35)
                    } else {
                        Color::TRANSPARENT
                    }
                });
            if selectable {
                line = line.on_click(move |_| pick(index)).focusable(false);
            }
            let padding = if wrap {
                Insets::xy(10.0, 6.0)
            } else {
                line = line.height(row_height);
                Insets::xy(10.0, 0.0)
            };
            let cells: Vec<AnyElement> = rows.with(|rows| {
                let Some(r) = rows.get(index) else {
                    return Vec::new();
                };
                columns
                    .iter()
                    .map(|c| {
                        let cell = c.frame(padding).role(Role::TableCell);
                        if let Some(build) = &c.cell {
                            cell.clip().child(build(r)).into_element()
                        } else if wrap {
                            cell.child(text((c.text)(r))).into_element()
                        } else {
                            let mut label = text((c.text)(r)).truncate();
                            if c.tabular {
                                label = label.tabular_numbers(true);
                            }
                            cell.child(label).into_element()
                        }
                    })
                    .collect()
            });
            line.children(cells)
        };
        let key = |item: &(u64, usize, usize)| (item.0, item.2);

        if wrap {
            let all = move || {
                view.with(|v| {
                    v.order
                        .iter()
                        .enumerate()
                        .map(|(pos, &i)| (v.generation, pos, i))
                        .collect::<Vec<_>>()
                })
            };
            return root.child(crate::layout::scroll_view(
                column().child(for_each(all, key, make_row)),
            ));
        }

        let initial = (f64::from(untracked(|| cx.window_size().height)) / height) as usize;
        let window = cx.signal(Window {
            first: 0,
            last: (initial + OVERSCAN + 1).min(MAX_MOUNTED),
            top: 0.0,
        });
        let visible = move || {
            let w = window.get();
            view.with(|v| {
                let last = w.last.min(v.order.len());
                let first = w.first.min(last);
                (first..last)
                    .map(|pos| (v.generation, pos, v.order[pos]))
                    .collect::<Vec<_>>()
            })
        };
        let body = Element::new(Body {
            scroll,
            window,
            row_height: height,
            count: 0,
            drag: None,
        })
        .handle(&body_handle)
        .scroll(true)
        .fill()
        .role(Role::ScrollView)
        .bind(
            Prop::bound(move || view.with(|v| v.order.len())),
            Invalidate::Layout,
            |b, n| b.count = n,
        )
        .child(
            column()
                .width(Length::Fill)
                .height(move || {
                    let n = view.with(|v| v.order.len());
                    (n as f64 * height).min(MAX_EXTENT) as f32
                })
                .child(
                    column()
                        .shrink(0)
                        .margin(move || Insets::new(window.get().top, 0.0, 0.0, 0.0))
                        .child(for_each(visible, key, make_row)),
                ),
        );
        root.child(body)
    }
}

fn header_row<T: 'static>(
    columns: &[DataColumn<T>],
    sort: Signal<Option<TableSort>>,
    wrap: bool,
) -> Element<Container> {
    row()
        .role(Role::TableRow)
        .shrink(0)
        .background(|| Cx::current().theme().colors.raised)
        .children(columns.iter().enumerate().map(|(index, column)| {
            let title = column.title.clone();
            let mut cell = column.frame(Insets::xy(10.0, 8.0)).role(Role::ColumnHeader);
            if column.order.is_some() {
                cell = cell.cursor(Cursor::Pointer).on_click(move |_| {
                    sort.update(|current| {
                        let descending =
                            matches!(*current, Some(s) if s.column == index && !s.descending);
                        *current = Some(TableSort {
                            column: index,
                            descending,
                        });
                    });
                });
            }
            let title = text(move || {
                let marker = match sort.get() {
                    Some(s) if s.column == index && s.descending => " ↓",
                    Some(s) if s.column == index => " ↑",
                    _ => "",
                };
                format!("{title}{marker}")
            });
            cell.child(if wrap { title } else { title.truncate() })
        }))
}

fn directed(order: Ordering, descending: bool) -> Ordering {
    if descending { order.reverse() } else { order }
}

/// Stable order of `keys`.
fn order_by<K>(keys: Vec<K>, descending: bool, compare: impl Fn(&K, &K) -> Ordering) -> Vec<usize> {
    let mut keyed: Vec<(K, usize)> = keys.into_iter().zip(0..).collect();
    keyed.sort_by(|a, b| directed(compare(&a.0, &b.0), descending));
    keyed.into_iter().map(|(_, i)| i).collect()
}

/// Sort key for a string cell. Numbers come before text, which keeps the
/// order consistent when a column mixes both.
enum CellKey {
    Number(f64),
    Text(String),
}

impl CellKey {
    fn parse(cell: &str) -> Self {
        match cell.parse::<f64>() {
            Ok(n) if !n.is_nan() => Self::Number(n),
            _ => Self::Text(cell.to_lowercase()),
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (Self::Number(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Number(_)) => Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}
