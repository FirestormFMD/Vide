//! Checkboxes, radios, switches, sliders, progress bars and icon buttons.

use vide_core::{
    Accessibility, AnyElement, Cursor, Element, Event, EventCx, IntoProp, Invalidate, MeasureCx,
    PaintCx, PointerEvent, Role, Signal, Style, Widget, WidgetState, column, component,
};
use vide_scene::{Quad, Rect, Size};

use crate::button::{Button, button};
use crate::text::TextBlock;

fn mark_style(style: &mut Style, state: WidgetState) {
    style.border_width = 1.0;
    style.border_color = style.theme.colors.line;
    style.background = if state.disabled {
        style.theme.colors.raised.with_alpha(0.4).into()
    } else {
        style.theme.colors.raised.into()
    };
}

fn labeled_measure(label: &mut TextBlock, cx: &mut MeasureCx<'_>, mark: f32) -> Size {
    let text = label.measure(cx);
    Size::new(mark + 8.0 + text.width, text.height.max(mark))
}

fn paint_label(label: &TextBlock, cx: &mut PaintCx<'_>, mark: f32) {
    let content = cx.content();
    let origin = vide_scene::Point::new(
        content.x + mark + 8.0,
        content.y + (content.height - cx.style().font_size * 1.4) / 2.0,
    );
    let style = cx.text_style();
    let mut layout = cx.layout_text(label.as_str(), &style, &vide_text::TextOptions::new());
    cx.draw_text_colored(&mut layout, origin, cx.style().text_color);
}

/// A checkbox with a text label.
pub struct CheckBox {
    label: TextBlock,
    checked: bool,
}

impl std::fmt::Debug for CheckBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckBox")
            .field("checked", &self.checked)
            .finish_non_exhaustive()
    }
}

/// A checkbox with a text label.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::checkbox;
///
/// let mut ui = TestUi::new(|cx| {
///     let on = cx.signal(false);
///     checkbox("Wi-Fi", on)
/// });
/// ui.click("Wi-Fi");
/// assert_eq!(ui.get("Wi-Fi").accessibility.checked, Some(true));
/// ```
pub fn checkbox<M>(label: impl IntoProp<String, M>, checked: Signal<bool>) -> Element<CheckBox> {
    Element::new(CheckBox {
        label: TextBlock::new(String::new()),
        checked: false,
    })
    .focusable(true)
    .on_click(move |_| checked.toggle())
    .bind(label.into_prop(), Invalidate::Layout, |c, v| {
        c.label.set_text(v);
    })
    .bind(
        vide_core::Prop::bound(move || checked.get()),
        Invalidate::Paint,
        |c, v| c.checked = v,
    )
}

impl Widget for CheckBox {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        labeled_measure(&mut self.label, cx, 18.0)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.content();
        let box_rect = Rect::new(b.x, b.y + (b.height - 18.0) / 2.0, 18.0, 18.0);
        let colors = cx.style().theme.colors;
        let fill = if self.checked {
            colors.indicator()
        } else {
            colors.raised
        };
        cx.quad(
            Quad::new(box_rect, fill)
                .radius(crate::control_radius(cx.style().theme, 4.0))
                .border(
                    1.0,
                    if self.checked {
                        colors.indicator()
                    } else {
                        colors.line
                    },
                ),
        );
        if self.checked {
            // A short down-stroke and a longer up-stroke form a check mark.
            let mark = check_mark(cx.style().theme);
            for (dx, dy) in [(4.0, 8.0), (5.5, 10.0), (7.0, 12.0)] {
                cx.quad(
                    Quad::new(Rect::new(box_rect.x + dx, box_rect.y + dy, 2.2, 2.2), mark)
                        .radius(1.0),
                );
            }
            for (dx, dy) in [(8.5, 10.0), (10.0, 7.5), (11.5, 5.0), (13.0, 3.0)] {
                cx.quad(
                    Quad::new(Rect::new(box_rect.x + dx, box_rect.y + dy, 2.2, 2.2), mark)
                        .radius(1.0),
                );
            }
        }
        paint_label(&self.label, cx, 18.0);
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::CheckBox;
        info.label = self.label.as_str().to_owned();
        info.checked = Some(self.checked);
    }

    fn stretches(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        true
    }

    fn clickable(&self) -> bool {
        true
    }
}

/// A radio button with a text label.
pub struct Radio {
    label: TextBlock,
    selected: bool,
}

impl std::fmt::Debug for Radio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Radio")
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

/// A radio button with a text label. Clicking selects it.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::radio;
///
/// let mut ui = TestUi::new(|cx| {
///     let on = cx.signal(false);
///     radio("Light", on)
/// });
/// ui.click("Light");
/// assert_eq!(ui.get("Light").accessibility.selected, Some(true));
/// ```
pub fn radio<M>(label: impl IntoProp<String, M>, selected: Signal<bool>) -> Element<Radio> {
    radio_element(
        label.into_prop(),
        move || selected.get(),
        move || {
            selected.set(true);
        },
    )
}

fn radio_element(
    label: vide_core::Prop<String>,
    is_selected: impl Fn() -> bool + Clone + 'static,
    choose: impl FnMut() + 'static,
) -> Element<Radio> {
    let mut choose = choose;
    let selected = is_selected.clone();
    Element::new(Radio {
        label: TextBlock::new(String::new()),
        selected: false,
    })
    .focusable(true)
    .selected(is_selected)
    .on_click(move |_| choose())
    .bind(label, Invalidate::Layout, |r, v| r.label.set_text(v))
    .bind(
        vide_core::Prop::bound(selected),
        Invalidate::Paint,
        |r, v| r.selected = v,
    )
}

impl Widget for Radio {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        labeled_measure(&mut self.label, cx, 18.0)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.content();
        let box_rect = Rect::new(b.x, b.y + (b.height - 18.0) / 2.0, 18.0, 18.0);
        let colors = cx.style().theme.colors;
        cx.quad(
            Quad::new(box_rect, colors.raised)
                .radius(crate::control_radius(cx.style().theme, 9.0))
                .border(
                    1.0,
                    if self.selected {
                        colors.indicator()
                    } else {
                        colors.line
                    },
                ),
        );
        if self.selected {
            cx.quad(
                Quad::new(box_rect.inset(5.0), colors.indicator())
                    .radius(crate::control_radius(cx.style().theme, 4.0)),
            );
        }
        paint_label(&self.label, cx, 18.0);
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Radio;
        info.label = self.label.as_str().to_owned();
        info.checked = Some(self.selected);
        info.selected = Some(self.selected);
    }

    fn stretches(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        true
    }

    fn clickable(&self) -> bool {
        true
    }
}

/// A group of radio buttons bound to one selected value.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::radio_group;
///
/// let mut ui = TestUi::new(|cx| {
///     let choice = cx.signal("Light");
///     radio_group(choice, ["Light", "Dark"])
/// });
/// ui.click("Dark");
/// assert_eq!(ui.get("Dark").accessibility.selected, Some(true));
/// ```
pub fn radio_group<T>(selected: Signal<T>, options: impl IntoIterator<Item = T>) -> AnyElement
where
    T: Clone + PartialEq + ToString + 'static,
{
    let options: Vec<T> = options.into_iter().collect();
    component(move |_cx| {
        column()
            .gap(8)
            .role(Role::RadioGroup)
            .children(options.into_iter().map(move |option| {
                let label = option.to_string();
                let value = option.clone();
                let current = option;
                radio_element(
                    vide_core::Prop::Fixed(label),
                    move || selected.get() == current,
                    move || selected.set(value.clone()),
                )
            }))
    })
}

/// A switch with a text label.
pub struct Switch {
    label: TextBlock,
    on: bool,
}

impl std::fmt::Debug for Switch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Switch")
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

/// A switch with a text label.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::switch;
///
/// let mut ui = TestUi::new(|cx| {
///     let on = cx.signal(false);
///     switch("Mute", on)
/// });
/// ui.click("Mute");
/// assert_eq!(ui.get("Mute").accessibility.checked, Some(true));
/// ```
pub fn switch<M>(label: impl IntoProp<String, M>, on: Signal<bool>) -> Element<Switch> {
    Element::new(Switch {
        label: TextBlock::new(String::new()),
        on: false,
    })
    .focusable(true)
    .on_click(move |_| on.toggle())
    .bind(label.into_prop(), Invalidate::Layout, |s, v| {
        s.label.set_text(v);
    })
    .bind(
        vide_core::Prop::bound(move || on.get()),
        Invalidate::Paint,
        |s, v| s.on = v,
    )
}

impl Widget for Switch {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        labeled_measure(&mut self.label, cx, 36.0)
    }

    fn style(&self, state: WidgetState, style: &mut Style) {
        let _ = (state, style);
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.content();
        let track = Rect::new(b.x, b.y + (b.height - 20.0) / 2.0, 36.0, 20.0);
        let colors = cx.style().theme.colors;
        cx.quad(
            Quad::new(
                track,
                if self.on {
                    colors.indicator()
                } else {
                    colors.track
                },
            )
            .radius(crate::control_radius(cx.style().theme, 10.0)),
        );
        let x = if self.on {
            track.right() - 18.0
        } else {
            track.x + 2.0
        };
        cx.quad(
            Quad::new(Rect::new(x, track.y + 2.0, 16.0, 16.0), colors.surface)
                .radius(crate::control_radius(cx.style().theme, 8.0)),
        );
        paint_label(&self.label, cx, 36.0);
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Switch;
        info.label = self.label.as_str().to_owned();
        info.checked = Some(self.on);
    }

    fn stretches(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        true
    }

    fn clickable(&self) -> bool {
        true
    }
}

/// A horizontal slider.
#[derive(Debug)]
pub struct Slider {
    value: f32,
    min: f32,
    max: f32,
    sink: Option<Signal<f32>>,
}

/// A slider over `0.0..=1.0`. Call [`SliderExt::range`] to change the range.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::slider;
///
/// let mut ui = TestUi::new(|cx| {
///     let volume = cx.signal(0.4);
///     slider(volume).label("Volume")
/// });
/// assert!(ui.get("Volume").accessibility.numeric_value.is_some());
/// ```
pub fn slider(value: Signal<f32>) -> Element<Slider> {
    Element::new(Slider {
        value: 0.0,
        min: 0.0,
        max: 1.0,
        sink: Some(value),
    })
    .height(24)
    .focusable(true)
    .cursor(Cursor::Pointer)
    .bind(
        vide_core::Prop::bound(move || value.get()),
        Invalidate::Paint,
        |s, v| s.value = v,
    )
}

impl Slider {
    fn set_from_x(&mut self, x: f32, width: f32) {
        let t = if width <= 0.0 {
            0.0
        } else {
            (x / width).clamp(0.0, 1.0)
        };
        let value = self.min + (self.max - self.min) * t;
        self.value = value;
        if let Some(sink) = self.sink {
            sink.set(value);
        }
    }

    fn nudge(&mut self, delta: f32) {
        let value = (self.value + delta).clamp(self.min, self.max);
        self.value = value;
        if let Some(sink) = self.sink {
            sink.set(value);
        }
    }
}

/// Options for [`slider`].
pub trait SliderExt: Sized {
    /// Sets the inclusive range.
    fn range(self, min: f32, max: f32) -> Self;
}

impl SliderExt for Element<Slider> {
    fn range(self, min: f32, max: f32) -> Self {
        self.bind(
            vide_core::Prop::Fixed((min, max)),
            Invalidate::Paint,
            |s, (min, max)| {
                s.min = min;
                s.max = max.max(min);
            },
        )
    }
}

impl Widget for Slider {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        Size::new(cx.width().definite().unwrap_or(160.0), 24.0)
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        match event {
            Event::PointerDown(PointerEvent { position, .. }) => {
                cx.capture_pointer();
                cx.request_focus();
                self.set_from_x(position.x, cx.bounds().width);
                cx.request_paint();
                cx.stop_propagation();
            }
            Event::PointerMove(PointerEvent { position, .. }) if cx.state().pressed => {
                self.set_from_x(position.x, cx.bounds().width);
                cx.request_paint();
            }
            Event::KeyDown(k) => {
                let step = ((self.max - self.min) / 20.0).max(0.01);
                match k.key {
                    vide_core::Key::Left | vide_core::Key::Down => {
                        self.nudge(-step);
                        cx.prevent_default();
                        cx.request_paint();
                    }
                    vide_core::Key::Right | vide_core::Key::Up => {
                        self.nudge(step);
                        cx.prevent_default();
                        cx.request_paint();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.content();
        let colors = cx.style().theme.colors;
        let mid = b.y + b.height / 2.0;
        cx.quad(
            Quad::new(Rect::new(b.x, mid - 2.0, b.width, 4.0), colors.track)
                .radius(crate::control_radius(cx.style().theme, 2.0)),
        );
        let t = if self.max > self.min {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        cx.quad(
            Quad::new(
                Rect::new(b.x, mid - 2.0, b.width * t, 4.0),
                colors.indicator(),
            )
            .radius(crate::control_radius(cx.style().theme, 2.0)),
        );
        let x = b.x + b.width * t;
        cx.quad(
            Quad::new(Rect::new(x - 7.0, mid - 7.0, 14.0, 14.0), colors.surface)
                .radius(crate::control_radius(cx.style().theme, 7.0))
                .border(2.0, colors.indicator()),
        );
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Slider;
        info.numeric_value = Some(f64::from(self.value));
        info.min_value = Some(f64::from(self.min));
        info.max_value = Some(f64::from(self.max));
        info.value = Some(format!("{:.2}", self.value));
    }

    fn focusable(&self) -> bool {
        true
    }
}

/// A progress bar.
#[derive(Debug)]
pub struct Progress {
    value: f32,
}

/// Shows completion from 0 to 1.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::progress;
///
/// let mut ui = TestUi::new(|_| progress(0.4).label("Download"));
/// assert!((ui.get("Download").accessibility.numeric_value.unwrap() - 0.4).abs() < 1e-5);
/// ```
pub fn progress<M>(value: impl IntoProp<f32, M>) -> Element<Progress> {
    Element::new(Progress { value: 0.0 }).height(8).bind(
        value.into_prop(),
        Invalidate::Paint,
        |p, v| {
            p.value = v.clamp(0.0, 1.0);
        },
    )
}

impl Widget for Progress {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        Size::new(cx.width().definite().unwrap_or(120.0), 8.0)
    }

    fn style(&self, _: WidgetState, style: &mut Style) {
        style.corners = vide_scene::Corners::all(crate::control_radius(style.theme, 4.0));
        style.background = style.theme.colors.track.into();
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.bounds();
        cx.quad(
            Quad::new(
                Rect::new(b.x, b.y, b.width * self.value, b.height),
                cx.style().theme.colors.indicator(),
            )
            .radius(crate::control_radius(cx.style().theme, 4.0)),
        );
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::ProgressBar;
        info.numeric_value = Some(f64::from(self.value));
        info.min_value = Some(0.0);
        info.max_value = Some(1.0);
        info.value = Some(format!("{:.0}%", self.value * 100.0));
    }
}

/// Creates a square button whose label is a short icon or glyph.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::icon_button;
///
/// let mut ui = TestUi::new(|_| icon_button("+"));
/// assert!(ui.exists("+"));
/// ```
pub fn icon_button<M>(label: impl IntoProp<String, M>) -> Element<Button> {
    button(label).size(36, 36)
}

#[allow(dead_code)]
fn _mark(style: &mut Style, state: WidgetState) {
    mark_style(style, state);
}

use vide_scene::Color;

/// Color of the check mark. `on_accent` is chosen for the main accent, so a
/// separate line accent falls back to the surface color when that reads better.
fn check_mark(theme: vide_core::Theme) -> Color {
    let colors = theme.colors;
    let Some(fill) = colors.line_accent else {
        return colors.on_accent;
    };
    let luminance = |c: Color| {
        let [r, g, b, _] = c.to_f32().map(|v| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let contrast = |c: Color| {
        let (a, b) = (luminance(c), luminance(fill));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    let mark = contrast(colors.on_accent);
    if mark < 3.0 && contrast(colors.surface) > mark {
        colors.surface
    } else {
        colors.on_accent
    }
}
