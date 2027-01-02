//! Scroll views, tabs, virtualized lists and split panes.

use std::hash::Hash;

use vide_core::{
    Accessibility, AnyElement, Cursor, Element, Event, IntoElement, LayoutCx, MeasureCx, PaintCx,
    Role, Signal, Style, Widget, WidgetState, column, component, for_each, row, show,
};
use vide_scene::Size;

use crate::ButtonExt;

/// A scrolling container. Created by [`scroll_view`].
#[derive(Debug, Default)]
pub struct ScrollView;

/// Scrolls `child` when it is taller or wider than the view.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{scroll_view, text};
///
/// let view = scroll_view(column().gap(8).children((0..20).map(|i| text(format!("Row {i}")))));
/// ```
pub fn scroll_view(child: impl IntoElement) -> Element<ScrollView> {
    Element::new(ScrollView)
        .scroll(true)
        .fill()
        .role(Role::ScrollView)
        .child(child)
}

impl Widget for ScrollView {
    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::ScrollView;
    }
}

/// A row of tabs and the panel for the selected tab.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{tab, tabs, text};
///
/// let mut ui = TestUi::new(|cx| {
///     let selected = cx.signal(0usize);
///     tabs(
///         selected,
///         [
///             tab("General", |_| text("General settings")),
///             tab("About", |_| text("About this app")),
///         ],
///     )
/// });
/// ui.click("About");
/// assert!(ui.exists("About this app"));
/// ```
pub fn tabs(selected: Signal<usize>, tabs: impl IntoIterator<Item = Tab>) -> AnyElement {
    let tabs: Vec<Tab> = tabs.into_iter().collect();
    component(move |_cx| {
        let labels: Vec<String> = tabs.iter().map(|t| t.label.clone()).collect();
        let panels = tabs.clone();
        column()
            .gap(12)
            .child(
                row()
                    .gap(4)
                    .role(Role::TabList)
                    .children(labels.into_iter().enumerate().map(move |(i, label)| {
                        crate::button(label)
                            .subtle()
                            .role(Role::Tab)
                            .selected(move || selected.get() == i)
                            .on_click(move |_| selected.set(i))
                    })),
            )
            .children(panels.into_iter().enumerate().map(move |(i, tab)| {
                show(
                    move || selected.get() == i,
                    move |cx| column().role(Role::TabPanel).child((tab.build)(cx)),
                )
            }))
    })
}

/// One tab and the content it shows.
#[derive(Clone)]
pub struct Tab {
    label: String,
    build: std::rc::Rc<dyn Fn(vide_core::Cx) -> AnyElement>,
}

impl std::fmt::Debug for Tab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Tab").field(&self.label).finish()
    }
}

/// Creates a tab.
pub fn tab<E: IntoElement + 'static>(
    label: impl Into<String>,
    build: impl Fn(vide_core::Cx) -> E + 'static,
) -> Tab {
    Tab {
        label: label.into(),
        build: std::rc::Rc::new(move |cx| build(cx).into_element()),
    }
}

/// The scrolling body of a virtual list.
#[derive(Debug)]
pub struct VirtualList {
    first: Signal<usize>,
    last: Signal<usize>,
    row_height: f32,
    count: usize,
}

impl Widget for VirtualList {
    fn after_layout(&mut self, cx: &mut LayoutCx<'_>) {
        let height = cx.content().height.max(1.0);
        let first = (cx.scroll().y / self.row_height).floor().max(0.0) as usize;
        let visible = (height / self.row_height).ceil() as usize + 2;
        let first = first.min(self.count);
        let last = (first + visible).min(self.count);
        if vide_core::untracked(|| self.first.get()) != first {
            self.first.set(first);
        }
        if vide_core::untracked(|| self.last.get()) != last {
            self.last.set(last);
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::List;
    }
}

/// A list that mounts only the rows near the visible area.
///
/// `row_height` is the height of every row in logical pixels.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{text, virtual_list};
///
/// let mut ui = TestUi::with_size(240.0, 120.0, |cx| {
///     let items = cx.signal((0..40).map(|i| format!("Row {i}")).collect::<Vec<_>>());
///     virtual_list(items, |row| row.clone(), 24.0, |_, row| text(move || row.get()))
/// });
/// assert!(ui.exists("Row 0"));
/// ```
pub fn virtual_list<T, K, E>(
    items: Signal<Vec<T>>,
    key: impl Fn(&T) -> K + Clone + 'static,
    row_height: f32,
    build: impl Fn(vide_core::Cx, Signal<T>) -> E + Clone + 'static,
) -> AnyElement
where
    T: Clone + PartialEq + 'static,
    K: Eq + Hash + Clone + 'static,
    E: IntoElement,
{
    let row_height = row_height.max(1.0);
    component(move |cx| {
        let first = cx.signal(0usize);
        let last = cx.signal(16usize);
        let window = move || {
            let list = items.get();
            let start = first.get().min(list.len());
            let end = last.get().min(list.len()).max(start);
            list[start..end].to_vec()
        };
        let count = move || items.get().len();
        Element::new(VirtualList {
            first,
            last,
            row_height,
            count: 0,
        })
        .scroll(true)
        .fill()
        .role(Role::List)
        .bind(
            vide_core::Prop::bound(count),
            vide_core::Invalidate::Layout,
            |w, n| w.count = n,
        )
        .child(
            column()
                .height(move || first.get() as f32 * row_height)
                .shrink(0),
        )
        .child(for_each(window, key.clone(), build.clone()))
        .child(column().height(move || {
            let total = items.get().len();
            let shown = last.get().min(total);
            total.saturating_sub(shown) as f32 * row_height
        }))
        .into_element()
    })
}

/// A draggable divider between two panes. Created by [`split_pane`].
#[derive(Debug)]
pub struct Splitter {
    ratio: Signal<f32>,
}

/// Splits space between `start` and `end`. `ratio` is the share given to `start`, from 0 to 1.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{split_pane, text};
///
/// let mut ui = TestUi::new(|cx| {
///     let ratio = cx.signal(0.4);
///     split_pane(ratio, text("Start"), text("End"))
/// });
/// assert!(ui.exists("Resize"));
/// ```
pub fn split_pane(
    ratio: Signal<f32>,
    start: impl IntoElement,
    end: impl IntoElement,
) -> AnyElement {
    let start = start.into_element();
    let end = end.into_element();
    component(move |cx| {
        let dragging = cx.signal(false);
        row()
            .fill()
            .on_event(move |event_cx, event| match event {
                Event::PointerMove(p) if dragging.get() => {
                    let bounds = event_cx.bounds();
                    if bounds.width > 1.0 {
                        ratio.set(
                            ((p.window_position.x - bounds.x) / bounds.width).clamp(0.05, 0.95),
                        );
                    }
                }
                Event::PointerUp(_) => dragging.set(false),
                _ => {}
            })
            .child(
                column()
                    .width(move || vide_core::percent(ratio.get() * 100.0))
                    .child(start),
            )
            .child(
                Element::new(Splitter { ratio })
                    .width(6)
                    .height(vide_core::Length::Fill)
                    .cursor(Cursor::ResizeHorizontal)
                    .role(Role::Splitter)
                    .label("Resize")
                    .on_event(move |event_cx, event| {
                        if matches!(event, Event::PointerDown(_)) {
                            dragging.set(true);
                            event_cx.capture_pointer();
                            event_cx.stop_propagation();
                        }
                    }),
            )
            .child(column().grow(1).child(end))
    })
}

impl Widget for Splitter {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
        Size::new(6.0, 6.0)
    }

    fn style(&self, state: WidgetState, style: &mut Style) {
        style.background = if state.hovered || state.pressed {
            style.theme.colors.indicator().into()
        } else {
            style.theme.colors.line.into()
        };
    }

    fn paint(&mut self, _: &mut PaintCx<'_>) {}

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Splitter;
        info.label = "Resize".into();
        info.numeric_value = Some(f64::from(self.ratio.get()));
        info.min_value = Some(0.0);
        info.max_value = Some(1.0);
    }

    fn cursor(&self) -> Option<Cursor> {
        Some(Cursor::ResizeHorizontal)
    }
}
