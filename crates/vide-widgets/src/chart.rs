//! Line, bar and pie charts with axes, a legend and a hover readout.

mod raster;
mod scale;

use std::f32::consts::TAU;
use std::rc::Rc;

use vide_core::{
    Accessibility, ColorScheme, Element, Event, EventCx, IntoProp, Invalidate, Key, MeasureCx,
    Modifiers, PaintCx, Prop, Role, Signal, Theme, Widget,
};
use vide_scene::{Color, ImageDraw, PhysicalSize, Point, Quad, Rect, Shadow, Size, Texture};
use vide_text::{TextLayout, TextOptions, TextStyle};

use raster::Canvas;
use scale::Scale;

/// One named series of values.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    /// Legend label.
    pub name: String,
    /// Values in order. Values with the same index in different series share
    /// a position. Non-finite values leave a gap.
    pub values: Vec<f32>,
    /// Optional series color. Charts pick a default that suits the theme when this is `None`.
    pub color: Option<Color>,
}

impl ChartSeries {
    /// Creates a series.
    pub fn new(name: impl Into<String>, values: impl Into<Vec<f32>>) -> Self {
        Self {
            name: name.into(),
            values: values.into(),
            color: None,
        }
    }

    /// Sets the series color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Kind of chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    /// Connected points.
    Line,
    /// Vertical bars.
    Bar,
    /// Pie slices. The first series is used.
    Pie,
}

const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const SWATCH: f32 = 10.0;
const MAX_LEGEND_ROWS: usize = 3;

type ValueFormat = Rc<dyn Fn(f32) -> String>;
type LabelFormat = Rc<dyn Fn(usize) -> String>;

/// A chart. Created by [`line_chart`], [`bar_chart`] or [`pie_chart`].
///
/// Line and bar charts show labelled axes and a zero line, and every chart
/// shows exact values under the pointer. Configure them with [`ChartExt`].
pub struct Chart {
    kind: ChartKind,
    series: Vec<ChartSeries>,
    labels: Vec<String>,
    label_format: Option<LabelFormat>,
    value_format: Option<ValueFormat>,
    tick_format: Option<ValueFormat>,
    axes: bool,
    zero_line: bool,
    include_zero: bool,
    legend: Option<bool>,
    tooltip: bool,
    hovered: Option<usize>,
    hovered_signal: Option<Signal<Option<usize>>>,
    cache: Option<Cache>,
}

/// Draws a line chart.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{ChartExt, ChartSeries, line_chart};
///
/// let chart = line_chart(vec![ChartSeries::new("Sales", vec![3.0, 5.0, 4.0, 8.0])])
///     .labels(vec!["Mon".into(), "Tue".into(), "Wed".into(), "Thu".into()])
///     .format_value(|v| format!("${v:.0}"));
/// ```
pub fn line_chart(series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    chart(ChartKind::Line, series)
}

/// Draws a bar chart. Bars start at zero.
///
/// ```
/// use vide_widgets::{ChartSeries, bar_chart};
///
/// let chart = bar_chart(vec![ChartSeries::new("Sales", vec![2.0, 4.0])]);
/// ```
pub fn bar_chart(series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    chart(ChartKind::Bar, series)
}

/// Draws a pie chart from the first series. [`ChartExt::labels`] names the
/// slices.
///
/// ```
/// use vide_widgets::{ChartExt, ChartSeries, pie_chart};
///
/// let chart = pie_chart(ChartSeries::new("Share", vec![3.0, 1.0]))
///     .labels(vec!["Desktop".into(), "Mobile".into()]);
/// ```
pub fn pie_chart(series: ChartSeries) -> Element<Chart> {
    chart(ChartKind::Pie, vec![series])
}

fn chart(kind: ChartKind, series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    Element::new(Chart {
        kind,
        series: series.into(),
        labels: Vec::new(),
        label_format: None,
        value_format: None,
        tick_format: None,
        axes: true,
        zero_line: true,
        include_zero: false,
        legend: None,
        tooltip: true,
        hovered: None,
        hovered_signal: None,
        cache: None,
    })
    .size(360, 220)
    .role(Role::Chart)
    .label(match kind {
        ChartKind::Line => "Line chart",
        ChartKind::Bar => "Bar chart",
        ChartKind::Pie => "Pie chart",
    })
}

/// Options for chart widgets.
pub trait ChartExt: Sized {
    /// Replaces the series from a signal.
    fn series(self, series: Signal<Vec<ChartSeries>>) -> Self;

    /// Names each position: the horizontal axis of line and bar charts, the
    /// slices of a pie chart, and the heading of the hover readout.
    ///
    /// Crowded axis labels are thinned out. Without labels, the axis numbers
    /// positions from 1.
    fn labels<M>(self, labels: impl IntoProp<Vec<String>, M>) -> Self;

    /// Computes the name of each zero-based position, for example as a date.
    /// Takes precedence over [`labels`](Self::labels).
    fn format_label(self, format: impl Fn(usize) -> String + 'static) -> Self;

    /// Formats values on the vertical axis and in the hover readout.
    ///
    /// By default the readout shows the exact value with grouped thousands,
    /// and the axis shortens large numbers, such as `15k`.
    fn format_value(self, format: impl Fn(f32) -> String + 'static) -> Self;

    /// Formats values on the vertical axis only, for shorter text than
    /// [`format_value`](Self::format_value) gives.
    fn format_tick(self, format: impl Fn(f32) -> String + 'static) -> Self;

    /// Shows or hides axis labels. Defaults to `true`.
    fn axes(self, show: bool) -> Self;

    /// Shows or hides the emphasized line at zero. It appears whenever the
    /// axis includes zero. Defaults to `true`.
    fn zero_line(self, show: bool) -> Self;

    /// Extends the axis of a line chart to include zero. Defaults to
    /// `false`, which fits the axis to the data. Bar charts always include
    /// zero.
    fn include_zero(self, include: bool) -> Self;

    /// Shows or hides the legend. By default it appears for two or more
    /// series, and for pie charts with labels.
    fn legend(self, show: bool) -> Self;

    /// Shows or hides the readout of values under the pointer. Defaults to
    /// `true`.
    ///
    /// A chart made focusable with [`Element::focusable`] also steps through
    /// values with the arrow keys, Home and End.
    fn tooltip(self, show: bool) -> Self;

    /// Writes the zero-based position under the pointer to `index`, or
    /// `None` when the pointer leaves the plot. Works with the tooltip off.
    fn hovered(self, index: Signal<Option<usize>>) -> Self;
}

fn set(chart: Element<Chart>, f: impl Fn(&mut Chart) + 'static) -> Element<Chart> {
    chart.bind(Prop::Fixed(()), Invalidate::Paint, move |chart, ()| {
        f(chart);
        chart.cache = None;
    })
}

impl ChartExt for Element<Chart> {
    fn series(self, series: Signal<Vec<ChartSeries>>) -> Self {
        self.bind(
            Prop::bound(move || series.get()),
            Invalidate::Paint,
            |chart, series| {
                chart.series = series;
                chart.cache = None;
                if chart.hovered.is_some_and(|i| !chart.has_value(i)) {
                    chart.set_hovered(None);
                }
            },
        )
    }

    fn labels<M>(self, labels: impl IntoProp<Vec<String>, M>) -> Self {
        self.bind(labels.into_prop(), Invalidate::Paint, |chart, labels| {
            chart.labels = labels;
            chart.cache = None;
        })
    }

    fn format_label(self, format: impl Fn(usize) -> String + 'static) -> Self {
        let format: LabelFormat = Rc::new(format);
        set(self, move |c| c.label_format = Some(format.clone()))
    }

    fn format_value(self, format: impl Fn(f32) -> String + 'static) -> Self {
        let format: ValueFormat = Rc::new(format);
        set(self, move |c| c.value_format = Some(format.clone()))
    }

    fn format_tick(self, format: impl Fn(f32) -> String + 'static) -> Self {
        let format: ValueFormat = Rc::new(format);
        set(self, move |c| c.tick_format = Some(format.clone()))
    }

    fn axes(self, show: bool) -> Self {
        set(self, move |c| c.axes = show)
    }

    fn zero_line(self, show: bool) -> Self {
        set(self, move |c| c.zero_line = show)
    }

    fn include_zero(self, include: bool) -> Self {
        set(self, move |c| c.include_zero = include)
    }

    fn legend(self, show: bool) -> Self {
        set(self, move |c| c.legend = Some(show))
    }

    fn tooltip(self, show: bool) -> Self {
        set(self, move |c| c.tooltip = show)
    }

    fn hovered(self, index: Signal<Option<usize>>) -> Self {
        set(self, move |c| c.hovered_signal = Some(index))
    }
}

#[derive(Clone, PartialEq)]
struct CacheKey {
    size: Size,
    scale: f32,
    theme: Theme,
    text: TextStyle,
}

/// Everything that stays the same while the pointer moves. Coordinates are
/// relative to the content box.
struct Cache {
    key: CacheKey,
    offset: Point,
    texture: Option<Texture>,
    colors: Vec<Color>,
    plot: Plot,
    texts: Vec<(TextLayout, Point)>,
    swatches: Vec<(Rect, Color)>,
}

enum Plot {
    Axes {
        rect: Rect,
        scale: Scale,
        count: usize,
        bars: bool,
    },
    Pie {
        center: (f32, f32),
        radius: f32,
        slices: Vec<(usize, f32, f32)>,
    },
}

impl Plot {
    fn x(&self, index: usize) -> f32 {
        match *self {
            Plot::Axes {
                rect, count, bars, ..
            } => {
                if bars {
                    rect.x + rect.width * (index as f32 + 0.5) / count.max(1) as f32
                } else if count <= 1 {
                    rect.x + rect.width / 2.0
                } else {
                    rect.x + rect.width * index as f32 / (count - 1) as f32
                }
            }
            Plot::Pie { center, .. } => center.0,
        }
    }

    fn y(&self, value: f64) -> f32 {
        match self {
            Plot::Axes { rect, scale, .. } => {
                rect.bottom() - rect.height * scale.fraction(value).clamp(0.0, 1.0)
            }
            Plot::Pie { center, .. } => center.1,
        }
    }

    fn hit(&self, p: Point) -> Option<usize> {
        match self {
            Plot::Axes {
                rect, count, bars, ..
            } => {
                if *count == 0 || !rect.inset(-GAP).contains(p) {
                    return None;
                }
                let t = ((p.x - rect.x) / rect.width.max(1.0)).clamp(0.0, 1.0);
                let i = if *bars {
                    (t * *count as f32).floor()
                } else {
                    (t * (*count - 1) as f32).round()
                };
                Some((i as usize).min(*count - 1))
            }
            Plot::Pie {
                center,
                radius,
                slices,
            } => {
                let (dx, dy) = (p.x - center.0, p.y - center.1);
                if dx.hypot(dy) > *radius {
                    return None;
                }
                let angle = pie_angle(dx, dy);
                slices
                    .iter()
                    .find(|(_, a, b)| angle >= *a && angle < *b)
                    .map(|(i, _, _)| *i)
            }
        }
    }
}

/// Angle clockwise from twelve o'clock, in `0..TAU`.
fn pie_angle(dx: f32, dy: f32) -> f32 {
    let a = dx.atan2(-dy);
    let a = if a < 0.0 { a + TAU } else { a };
    if a >= TAU { 0.0 } else { a }
}

const DARK_PALETTE: [u32; 7] = [
    0xF0B429, 0x6EA0FF, 0xF0716B, 0xB18CF0, 0x5CC98A, 0xF08CC8, 0x3CCFC4,
];
const LIGHT_PALETTE: [u32; 7] = [
    0xB86E00, 0x2F6BD8, 0xC93A35, 0x7B4FC4, 0x23854B, 0xC23C8E, 0x0B8A82,
];

/// The accent followed by palette colors that stand apart from it.
fn palette(theme: &Theme) -> Vec<Color> {
    let accent = theme.colors.indicator();
    let base = match theme.scheme {
        ColorScheme::Light => LIGHT_PALETTE,
        ColorScheme::Dark => DARK_PALETTE,
    };
    let [_, a0, b0, _] = accent.to_oklab();
    let (mut far, mut near): (Vec<Color>, Vec<Color>) =
        base.into_iter().map(Color::hex).partition(|c| {
            let [_, a, b, _] = c.to_oklab();
            (a - a0).hypot(b - b0) > 0.07
        });
    far.append(&mut near);
    far.insert(0, accent);
    far
}

fn finite(values: &[f32], i: usize) -> Option<f32> {
    values.get(i).copied().filter(|v| v.is_finite())
}

impl Chart {
    fn count(&self) -> usize {
        match self.kind {
            ChartKind::Pie => self.series.first().map_or(0, |s| s.values.len()),
            _ => self
                .series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        }
    }

    fn has_value(&self, i: usize) -> bool {
        match self.kind {
            ChartKind::Pie => self
                .series
                .first()
                .and_then(|s| finite(&s.values, i))
                .is_some_and(|v| v > 0.0),
            _ => self.series.iter().any(|s| finite(&s.values, i).is_some()),
        }
    }

    fn has_labels(&self) -> bool {
        self.label_format.is_some() || !self.labels.is_empty()
    }

    fn label_at(&self, i: usize) -> Option<String> {
        match &self.label_format {
            Some(f) => Some(f(i)),
            None => self.labels.get(i).cloned(),
        }
    }

    fn value_text(&self, v: f32) -> String {
        match &self.value_format {
            Some(f) => f(v),
            None => scale::exact_text(v),
        }
    }

    fn tick_text(&self, scale: &Scale, v: f64) -> String {
        match self.tick_format.as_ref().or(self.value_format.as_ref()) {
            Some(f) => f(v as f32),
            None => scale.tick_text(v),
        }
    }

    fn set_hovered(&mut self, index: Option<usize>) -> bool {
        if self.hovered == index {
            return false;
        }
        self.hovered = index;
        if let Some(signal) = self.hovered_signal
            && signal.is_alive()
        {
            signal.set_if_changed(index);
        }
        true
    }

    /// Rows of the readout: color index, name and value.
    fn readout(&self, i: usize) -> Vec<(usize, String, String)> {
        if self.kind == ChartKind::Pie {
            let Some(s) = self.series.first() else {
                return Vec::new();
            };
            let Some(v) = finite(&s.values, i) else {
                return Vec::new();
            };
            let total: f64 = s
                .values
                .iter()
                .filter(|v| v.is_finite() && **v > 0.0)
                .map(|v| f64::from(*v))
                .sum();
            let share = f64::from(v) / total * 100.0;
            let name = self.label_at(i).unwrap_or_else(|| (i + 1).to_string());
            return vec![(i, name, format!("{} ({share:.1}%)", self.value_text(v)))];
        }
        self.series
            .iter()
            .enumerate()
            .filter_map(|(n, s)| {
                finite(&s.values, i).map(|v| (n, s.name.clone(), self.value_text(v)))
            })
            .collect()
    }

    fn heading(&self, i: usize) -> Option<String> {
        if self.kind == ChartKind::Pie {
            self.series.first().map(|s| s.name.clone())
        } else {
            self.label_at(i)
        }
    }

    fn value_range(&self) -> (f64, f64) {
        let (mut min, mut max) = self
            .series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .filter(|v| v.is_finite())
            .map(f64::from)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
        if self.kind == ChartKind::Bar {
            return (0.0, if max > 0.0 { max } else { 1.0 });
        }
        if self.include_zero && min <= max {
            min = min.min(0.0);
            max = max.max(0.0);
        }
        (min, max)
    }

    fn build(&self, cx: &mut PaintCx<'_>, key: CacheKey) -> Cache {
        let theme = key.theme;
        let colors = theme.colors;
        let size = key.size;
        let palette = palette(&theme);
        let pick = |i: usize| palette[i % palette.len()];
        let series_colors: Vec<Color> = if self.kind == ChartKind::Pie {
            let fixed = self.series.first().and_then(|s| s.color);
            (0..self.count())
                .map(|i| fixed.unwrap_or_else(|| pick(i)))
                .collect()
        } else {
            self.series
                .iter()
                .enumerate()
                .map(|(i, s)| s.color.unwrap_or_else(|| pick(i)))
                .collect()
        };

        let style = key.text.clone().size(theme.type_scale.sm);
        let strong = style.clone().color(colors.text);
        let soft = style.color(colors.muted);
        let mut texts = Vec::new();
        let mut swatches = Vec::new();

        // Legend.
        let mut top = PAD;
        let auto = if self.kind == ChartKind::Pie {
            self.has_labels()
        } else {
            self.series.len() > 1
        };
        if self.legend.unwrap_or(auto) {
            let entries: Vec<(usize, String)> = if self.kind == ChartKind::Pie {
                (0..self.count())
                    .filter(|i| self.has_value(*i))
                    .map(|i| (i, self.label_at(i).unwrap_or_else(|| (i + 1).to_string())))
                    .collect()
            } else {
                self.series
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i, s.name.clone()))
                    .collect()
            };
            let limit = (size.width - 2.0 * PAD - SWATCH - 6.0).max(1.0);
            let (mut x, mut row, mut row_h) = (PAD, 0, 0.0f32);
            for (i, name) in entries {
                let layout = one_line(cx, &name, &strong, limit);
                let t = layout.size();
                let w = SWATCH + 6.0 + t.width;
                if x > PAD && x + w > size.width - PAD {
                    row += 1;
                    if row == MAX_LEGEND_ROWS {
                        row_h = 0.0;
                        break;
                    }
                    x = PAD;
                    top += row_h + 4.0;
                }
                row_h = row_h.max(t.height).max(SWATCH);
                swatches.push((
                    Rect::new(x, top + (row_h - SWATCH) / 2.0, SWATCH, SWATCH),
                    series_colors[i],
                ));
                texts.push((layout, Point::new(x + SWATCH + 6.0, top)));
                x += w + 16.0;
            }
            if !swatches.is_empty() {
                top += row_h + GAP;
            }
        }

        let area = Rect::new(
            PAD,
            top,
            (size.width - 2.0 * PAD).max(1.0),
            (size.height - top - PAD).max(1.0),
        );
        let raster_scale = key.scale.max(1.0);
        let width = (size.width * raster_scale).round().max(1.0) as u32;
        let height = (size.height * raster_scale).round().max(1.0) as u32;
        let mut canvas = Canvas::new(width, height, raster_scale, colors.surface);

        let plot = if self.kind == ChartKind::Pie {
            let plot = self.pie(area);
            if let Plot::Pie {
                center,
                radius,
                slices,
            } = &plot
            {
                for &(i, a, b) in slices {
                    canvas.slice(*center, *radius, a, b, series_colors[i]);
                }
            }
            plot
        } else {
            let plot = self.axes_plot(cx, area, &soft, &mut texts);
            self.draw_axes_plot(&mut canvas, &plot, &series_colors, &theme);
            plot
        };

        Cache {
            key,
            offset: Point::ZERO,
            texture: Texture::from_rgba8(PhysicalSize::new(width, height), &canvas.into_rgba8())
                .ok(),
            colors: series_colors,
            plot,
            texts,
            swatches,
        }
    }

    fn pie(&self, area: Rect) -> Plot {
        let values = self.series.first().map_or(&[][..], |s| &s.values[..]);
        let valid = || {
            values
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_finite() && **v > 0.0)
        };
        let total: f64 = valid().map(|(_, v)| f64::from(*v)).sum();
        let mut sum = 0.0;
        let mut start = 0.0;
        let slices = valid()
            .map(|(i, v)| {
                sum += f64::from(*v);
                let end = (sum / total) as f32 * TAU;
                let slice = (i, start, end);
                start = end;
                slice
            })
            .collect();
        let c = area.center();
        Plot::Pie {
            center: (c.x, c.y),
            radius: area.width.min(area.height) / 2.0,
            slices,
        }
    }

    fn axes_plot(
        &self,
        cx: &mut PaintCx<'_>,
        area: Rect,
        style: &TextStyle,
        texts: &mut Vec<(TextLayout, Point)>,
    ) -> Plot {
        let count = self.count();
        let bars = self.kind == ChartKind::Bar;
        let (min, max) = self.value_range();
        let line_h = one_line(cx, "0", style, 100.0).size().height.max(1.0);
        let target = ((area.height / (line_h * 2.5)) as usize).clamp(2, 8);
        let scale = Scale::new(min, max, target);
        if !self.axes {
            return Plot::Axes {
                rect: area,
                scale,
                count,
                bars,
            };
        }

        let ticks: Vec<(f64, TextLayout)> = scale
            .ticks
            .iter()
            .map(|&v| {
                let text = self.tick_text(&scale, v);
                (v, one_line(cx, &text, style, (area.width * 0.4).max(1.0)))
            })
            .collect();
        let left = ticks
            .iter()
            .map(|(_, t)| t.size().width)
            .fold(0.0, f32::max)
            + GAP;
        let label_limit = (area.width * 0.3).max(40.0);
        let label = |i: usize| self.label_at(i).unwrap_or_else(|| (i + 1).to_string());

        // Measure a sample to choose how many labels fit.
        let mut widest = 0.0f32;
        if count > 0 {
            let samples = count.min(12);
            for n in 0..samples {
                let i = if samples == 1 {
                    0
                } else {
                    n * (count - 1) / (samples - 1)
                };
                widest = widest.max(one_line(cx, &label(i), style, label_limit).size().width);
            }
        }
        let right = if bars || count <= 1 {
            4.0
        } else {
            (widest / 2.0).max(4.0)
        };
        let below = if count > 0 {
            line_h + 6.0
        } else {
            line_h / 2.0
        };
        let rect = Rect::new(
            area.x + left,
            area.y + line_h / 2.0,
            (area.width - left - right).max(1.0),
            (area.height - line_h / 2.0 - below).max(1.0),
        );
        let plot = Plot::Axes {
            rect,
            scale,
            count,
            bars,
        };

        for (v, layout) in ticks {
            let t = layout.size();
            let at = Point::new(rect.x - GAP - t.width, plot.y(v) - t.height / 2.0);
            texts.push((layout, at));
        }

        if count > 0 {
            let spacing = if bars {
                rect.width / count as f32
            } else {
                rect.width / count.saturating_sub(1).max(1) as f32
            };
            let step = scale::label_step(((widest + 16.0) / spacing).ceil().max(1.0) as usize);
            let mut end = f32::NEG_INFINITY;
            for i in (0..count).step_by(step) {
                let layout = one_line(cx, &label(i), style, label_limit);
                let w = layout.size().width;
                let x = (plot.x(i) - w / 2.0).min(area.right() - w).max(area.x);
                if x < end + GAP {
                    continue;
                }
                end = x + w;
                texts.push((layout, Point::new(x, rect.bottom() + 6.0)));
            }
        }
        plot
    }

    fn draw_axes_plot(&self, canvas: &mut Canvas, plot: &Plot, colors: &[Color], theme: &Theme) {
        let Plot::Axes {
            rect,
            scale,
            count,
            bars,
        } = plot
        else {
            return;
        };
        let zero = self.zero_line && scale.has_zero();
        for &v in &scale.ticks {
            if !(zero && v == 0.0) {
                canvas.rule(rect.x, plot.y(v), rect.width, 1.0, theme.colors.line);
            }
        }
        if zero {
            canvas.rule(rect.x, plot.y(0.0), rect.width, 1.5, theme.colors.muted);
        }
        if *count == 0 {
            return;
        }
        let y = |v: f32| plot.y(f64::from(v));
        if *bars {
            let group = rect.width / *count as f32 * 0.7;
            let w = group / self.series.len().max(1) as f32;
            let base = plot.y(0.0);
            for (n, s) in self.series.iter().enumerate() {
                for i in 0..s.values.len() {
                    if let Some(v) = finite(&s.values, i) {
                        let top = y(v);
                        let x = plot.x(i) - group / 2.0 + w * n as f32;
                        canvas.rect(Rect::new(x, top, w, base - top), colors[n]);
                    }
                }
            }
            return;
        }
        let markers = rect.width / *count as f32 >= 14.0;
        for (s, &color) in self.series.iter().zip(colors) {
            let at = |i: usize| finite(&s.values, i).map(|v| (plot.x(i), y(v)));
            let mut previous = None;
            for i in 0..s.values.len() {
                let point = at(i);
                if let (Some(a), Some(b)) = (previous, point) {
                    canvas.line(a, b, 2.0, color);
                }
                previous = point;
            }
            for i in 0..s.values.len() {
                let Some(p) = at(i) else { continue };
                let alone = (i == 0 || at(i - 1).is_none()) && at(i + 1).is_none();
                if markers || alone {
                    canvas.disk(p, 3.0, color);
                }
            }
        }
    }

    fn draw_hover(&self, cx: &mut PaintCx<'_>, cache: &Cache, origin: Point, i: usize) {
        let theme = cache.key.theme;
        let colors = theme.colors;
        let rows = self.readout(i);
        if rows.is_empty() {
            return;
        }
        let (anchor_x, anchor_y) = match &cache.plot {
            Plot::Axes {
                rect, count, bars, ..
            } => {
                let x = origin.x + cache.plot.x(i);
                if *bars {
                    let w = rect.width / *count as f32;
                    cx.fill_rect(
                        Rect::new(x - w / 2.0, origin.y + rect.y, w, rect.height),
                        colors.text.with_alpha(0.08),
                    );
                } else {
                    cx.fill_rect(
                        Rect::new(x - 0.5, origin.y + rect.y, 1.0, rect.height),
                        colors.muted,
                    );
                }
                let mut top = rect.bottom();
                for (n, _, _) in &rows {
                    let Some(v) = finite(&self.series[*n].values, i) else {
                        continue;
                    };
                    let y = cache.plot.y(f64::from(v));
                    top = top.min(y);
                    if !*bars {
                        let dot = Rect::new(x - 5.0, origin.y + y - 5.0, 10.0, 10.0);
                        cx.quad(
                            Quad::new(dot, cache.colors[*n])
                                .radius(5.0)
                                .border(2.0, colors.surface),
                        );
                    }
                }
                (cache.plot.x(i), top)
            }
            Plot::Pie {
                center,
                radius,
                slices,
            } => {
                let mid = slices
                    .iter()
                    .find(|s| s.0 == i)
                    .map_or(0.0, |s| (s.1 + s.2) / 2.0);
                let r = radius * 0.6;
                (center.0 + r * mid.sin(), center.1 - r * mid.cos())
            }
        };
        if !self.tooltip {
            return;
        }

        let size = cache.key.size;
        let style = cache
            .key
            .text
            .clone()
            .size(theme.type_scale.sm)
            .color(colors.text);
        let bold = style.clone().weight(600);
        let inner = 8.0;
        let limit = (size.width - 2.0 * inner - 8.0).max(40.0);
        let heading = self
            .heading(i)
            .filter(|h| !h.is_empty())
            .map(|h| one_line(cx, &h, &bold, limit));
        let lines: Vec<(Color, TextLayout, TextLayout)> = rows
            .iter()
            .map(|(n, name, value)| {
                let value = one_line(cx, value, &bold, limit);
                let room = (limit - value.size().width - SWATCH - 18.0).max(20.0);
                (cache.colors[*n], one_line(cx, name, &style, room), value)
            })
            .collect();
        let mut w = heading.as_ref().map_or(0.0, |h| h.size().width);
        let mut h = heading.as_ref().map_or(0.0, |h| h.size().height + 4.0);
        for (_, name, value) in &lines {
            w = w.max(SWATCH + 6.0 + name.size().width + 12.0 + value.size().width);
            h += value.size().height.max(name.size().height) + 2.0;
        }
        let (bw, bh) = (w + 2.0 * inner, h + 2.0 * inner - 2.0);
        let mut bx = anchor_x + 12.0;
        if bx + bw > size.width - 4.0 {
            bx = anchor_x - 12.0 - bw;
        }
        let bx = origin.x + bx.min(size.width - bw - 4.0).max(4.0);
        let by = origin.y + (anchor_y - bh / 2.0).min(size.height - bh - 4.0).max(4.0);
        let frame = Rect::new(bx, by, bw, bh);
        let radius = crate::control_radius(theme, theme.radii.sm);
        cx.shadow(
            Shadow::new(frame, Color::BLACK.with_alpha(0.25))
                .radius(radius)
                .offset(0.0, 2.0)
                .blur(8.0),
        );
        cx.quad(
            Quad::new(frame, colors.raised.with_alpha(1.0))
                .radius(radius)
                .border(1.0, colors.muted.with_alpha(0.5)),
        );
        let mut y = by + inner;
        if let Some(heading) = &heading {
            cx.draw_text(heading, (bx + inner, y));
            y += heading.size().height + 4.0;
        }
        for (color, name, value) in &lines {
            let lh = value.size().height.max(name.size().height);
            swatch(cx, bx + inner, y + (lh - SWATCH) / 2.0, *color, theme);
            cx.draw_text(name, (bx + inner + SWATCH + 6.0, y));
            cx.draw_text(value, (bx + bw - inner - value.size().width, y));
            y += lh + 2.0;
        }
    }

    fn step(&self, key: Key) -> Option<usize> {
        let count = self.count();
        let valid = |i: &usize| self.has_value(*i);
        match key {
            Key::Home => (0..count).find(valid),
            Key::End => (0..count).rev().find(valid),
            Key::Right => match self.hovered {
                Some(i) => (i + 1..count).find(valid).or(Some(i)),
                None => (0..count).find(valid),
            },
            Key::Left => match self.hovered {
                Some(i) => (0..i).rev().find(valid).or(Some(i)),
                None => (0..count).rev().find(valid),
            },
            _ => None,
        }
    }
}

fn one_line(cx: &mut PaintCx<'_>, text: &str, style: &TextStyle, limit: f32) -> TextLayout {
    let layout = cx.layout_text(text, style, &TextOptions::new());
    if layout.size().width <= limit {
        layout
    } else {
        cx.layout_text(
            text,
            style,
            &TextOptions::new().max_width(limit).max_lines(1),
        )
    }
}

fn swatch(cx: &mut PaintCx<'_>, x: f32, y: f32, color: Color, theme: Theme) {
    cx.quad(
        Quad::new(Rect::new(x, y, SWATCH, SWATCH), color).radius(crate::control_radius(theme, 2.0)),
    );
}

impl Widget for Chart {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        Size::new(
            cx.width().definite().unwrap_or(360.0),
            cx.height().definite().unwrap_or(220.0),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let bounds = cx.content();
        if bounds.is_empty() {
            self.cache = None;
            return;
        }
        let key = CacheKey {
            size: bounds.size(),
            scale: cx.scale(),
            theme: cx.style().theme,
            text: cx.text_style(),
        };
        let mut cache = match self.cache.take() {
            Some(cache) if cache.key == key => cache,
            _ => self.build(cx, key),
        };
        let outer = cx.bounds();
        cache.offset = Point::new(bounds.x - outer.x, bounds.y - outer.y);
        let origin = Point::new(bounds.x, bounds.y);
        cx.clip(bounds, 0.0, |cx| {
            if let Some(texture) = &cache.texture {
                cx.image(ImageDraw::new(texture, bounds));
            }
            for (r, color) in &cache.swatches {
                swatch(cx, origin.x + r.x, origin.y + r.y, *color, cache.key.theme);
            }
            for (layout, at) in &cache.texts {
                cx.draw_text(layout, (origin.x + at.x, origin.y + at.y));
            }
            if let Some(i) = self.hovered {
                self.draw_hover(cx, &cache, origin, i);
            }
        });
        self.cache = Some(cache);
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        if !self.tooltip && self.hovered_signal.is_none() {
            return;
        }
        let next = match event {
            Event::PointerMove(e) | Event::PointerDown(e) => {
                let Some(cache) = &self.cache else { return };
                let p = e.position.offset(-cache.offset.x, -cache.offset.y);
                cache.plot.hit(p).filter(|i| self.has_value(*i))
            }
            Event::PointerLeave | Event::FocusLost => None,
            Event::KeyDown(k) if k.modifiers == Modifiers::NONE => {
                if k.key == Key::Escape && self.hovered.is_some() {
                    cx.prevent_default();
                    None
                } else if let Some(i) = self.step(k.key) {
                    cx.prevent_default();
                    cx.stop_propagation();
                    Some(i)
                } else {
                    return;
                }
            }
            _ => return,
        };
        if self.set_hovered(next) {
            cx.request_paint();
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Chart;
        if let Some(i) = self.hovered {
            let rows = self
                .readout(i)
                .into_iter()
                .map(|(_, name, value)| format!("{name}: {value}"))
                .collect::<Vec<_>>()
                .join(", ");
            info.value = Some(match self.heading(i) {
                Some(h) if !h.is_empty() => format!("{h}, {rows}"),
                _ => rows,
            });
            return;
        }
        info.value = Some(
            self.series
                .iter()
                .map(|s| format!("{}: {}", s.name, s.values.len()))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
}
