//! Line, bar and pie charts drawn into a texture.

use vide_core::{
    Accessibility, Element, Invalidate, MeasureCx, PaintCx, Prop, Role, Signal, Widget,
};
use vide_scene::{Color, ImageDraw, PhysicalSize, Rect, Size, Texture};

/// One named series of values.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    /// Legend label.
    pub name: String,
    /// Values in order.
    pub values: Vec<f32>,
    /// Optional series color. Charts pick a default when this is `None`.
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

/// A chart. Created by [`line_chart`], [`bar_chart`] or [`pie_chart`].
pub struct Chart {
    kind: ChartKind,
    series: Vec<ChartSeries>,
    texture: Option<Texture>,
    last: Option<(u32, u32, u64)>,
}

/// Draws a line chart.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{ChartSeries, line_chart};
///
/// let chart = line_chart(vec![ChartSeries::new("Sales", vec![3.0, 5.0, 4.0, 8.0])]);
/// ```
pub fn line_chart(series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    chart(ChartKind::Line, series)
}

/// Draws a bar chart.
pub fn bar_chart(series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    chart(ChartKind::Bar, series)
}

/// Draws a pie chart from the first series.
pub fn pie_chart(series: ChartSeries) -> Element<Chart> {
    chart(ChartKind::Pie, vec![series])
}

fn chart(kind: ChartKind, series: impl Into<Vec<ChartSeries>>) -> Element<Chart> {
    let series = series.into();
    Element::new(Chart {
        kind,
        series: series.clone(),
        texture: None,
        last: None,
    })
    .size(360, 220)
    .role(Role::Chart)
    .label(match kind {
        ChartKind::Line => "Line chart",
        ChartKind::Bar => "Bar chart",
        ChartKind::Pie => "Pie chart",
    })
    .bind(Prop::Fixed(series), Invalidate::Paint, |chart, series| {
        chart.series = series;
        chart.last = None;
    })
}

/// Options for chart widgets.
pub trait ChartExt: Sized {
    /// Replaces the series from a signal.
    fn series(self, series: Signal<Vec<ChartSeries>>) -> Self;
}

impl ChartExt for Element<Chart> {
    fn series(self, series: Signal<Vec<ChartSeries>>) -> Self {
        self.bind(
            Prop::bound(move || series.get()),
            Invalidate::Paint,
            |chart, series| {
                chart.series = series;
                chart.last = None;
            },
        )
    }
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
        let scale = cx.scale().max(1.0);
        let width = (bounds.width * scale).round().max(1.0) as u32;
        let height = (bounds.height * scale).round().max(1.0) as u32;
        let stamp = series_stamp(&self.series);
        if self.last != Some((width, height, stamp)) {
            let colors = cx.style().theme.colors;
            let pixels = rasterize(
                self.kind,
                &self.series,
                width,
                height,
                colors.surface,
                colors.line,
                colors.text,
                colors.accent,
            );
            self.texture = Texture::from_rgba8(PhysicalSize::new(width, height), &pixels).ok();
            self.last = Some((width, height, stamp));
        }
        if let Some(texture) = &self.texture {
            cx.image(ImageDraw::new(
                texture,
                Rect::new(bounds.x, bounds.y, bounds.width, bounds.height),
            ));
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Chart;
        info.value = Some(
            self.series
                .iter()
                .map(|s| format!("{}: {}", s.name, s.values.len()))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
}

fn series_stamp(series: &[ChartSeries]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for item in series {
        for byte in item.name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for value in &item.values {
            hash ^= u64::from(value.to_bits());
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

const PALETTE: [u32; 6] = [0x00B8B0, 0xE0A100, 0xD4534E, 0x5B8DEF, 0x8E6AC8, 0x3FA36A];

#[allow(clippy::too_many_arguments)]
fn rasterize(
    kind: ChartKind,
    series: &[ChartSeries],
    width: u32,
    height: u32,
    background: Color,
    grid: Color,
    text: Color,
    accent: Color,
) -> Vec<u8> {
    let mut canvas = CanvasBuf::new(width, height, background);
    match kind {
        ChartKind::Pie => draw_pie(&mut canvas, series, accent),
        ChartKind::Bar => draw_bars(&mut canvas, series, grid, text, accent),
        ChartKind::Line => draw_lines(&mut canvas, series, grid, text, accent),
    }
    canvas.pixels
}

fn draw_lines(
    canvas: &mut CanvasBuf,
    series: &[ChartSeries],
    grid: Color,
    _text: Color,
    accent: Color,
) {
    let plot = canvas.plot_rect();
    canvas.grid(plot, grid);
    let (min, max) = value_range(series);
    for (index, item) in series.iter().enumerate() {
        let color = series_color(item, index, accent);
        let points = item
            .values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let x = if item.values.len() <= 1 {
                    plot.0 + plot.2 / 2.0
                } else {
                    plot.0 + plot.2 * (i as f32) / (item.values.len() - 1) as f32
                };
                let t = if (max - min).abs() < f32::EPSILON {
                    0.5
                } else {
                    (value - min) / (max - min)
                };
                (x, plot.1 + plot.3 * (1.0 - t))
            })
            .collect::<Vec<_>>();
        for pair in points.windows(2) {
            canvas.line(pair[0], pair[1], color, 2.0);
        }
        for point in points {
            canvas.disk(point.0, point.1, 3.0, color);
        }
    }
}

fn draw_bars(
    canvas: &mut CanvasBuf,
    series: &[ChartSeries],
    grid: Color,
    _text: Color,
    accent: Color,
) {
    let plot = canvas.plot_rect();
    canvas.grid(plot, grid);
    let count = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    if count == 0 {
        return;
    }
    let groups = series.len().max(1);
    let group_w = plot.2 / count as f32;
    let bar_w = (group_w * 0.7 / groups as f32).max(2.0);
    let max = series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0_f32, f32::max)
        .max(1.0);
    for (s, item) in series.iter().enumerate() {
        let color = series_color(item, s, accent);
        for (i, value) in item.values.iter().enumerate() {
            let h = plot.3 * (*value / max).clamp(0.0, 1.0);
            let x = plot.0 + group_w * i as f32 + group_w * 0.15 + bar_w * s as f32;
            let y = plot.1 + plot.3 - h;
            canvas.fill_rect(x, y, bar_w, h, color);
        }
    }
}

fn draw_pie(canvas: &mut CanvasBuf, series: &[ChartSeries], accent: Color) {
    let values = series.first().map(|s| s.values.as_slice()).unwrap_or(&[]);
    let total: f32 = values.iter().copied().filter(|v| *v > 0.0).sum();
    if total <= 0.0 {
        return;
    }
    let cx = canvas.width as f32 / 2.0;
    let cy = canvas.height as f32 / 2.0;
    let radius = (canvas.width.min(canvas.height) as f32) * 0.38;
    let mut angle = -std::f32::consts::FRAC_PI_2;
    for (i, value) in values.iter().enumerate() {
        if *value <= 0.0 {
            continue;
        }
        let sweep = (*value / total) * std::f32::consts::TAU;
        let color = series
            .first()
            .and_then(|s| s.color)
            .unwrap_or_else(|| Color::hex(PALETTE[i % PALETTE.len()]));
        let _ = accent;
        canvas.pie_slice(cx, cy, radius, angle, angle + sweep, color);
        angle += sweep;
    }
}

fn series_color(series: &ChartSeries, index: usize, accent: Color) -> Color {
    series.color.unwrap_or_else(|| {
        if index == 0 {
            accent
        } else {
            Color::hex(PALETTE[index % PALETTE.len()])
        }
    })
}

fn value_range(series: &[ChartSeries]) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for value in series.iter().flat_map(|s| s.values.iter().copied()) {
        min = min.min(value);
        max = max.max(value);
    }
    if !min.is_finite() || !max.is_finite() {
        (0.0, 1.0)
    } else if (max - min).abs() < f32::EPSILON {
        (min - 1.0, max + 1.0)
    } else {
        (min, max)
    }
}

struct CanvasBuf {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl CanvasBuf {
    fn new(width: u32, height: u32, background: Color) -> Self {
        let mut pixels = vec![0; (width * height * 4) as usize];
        let rgba = color_bytes(background);
        for chunk in pixels.as_chunks_mut::<4>().0 {
            chunk.copy_from_slice(&rgba);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn plot_rect(&self) -> (f32, f32, f32, f32) {
        let pad = 16.0;
        (
            pad,
            pad,
            (self.width as f32 - pad * 2.0).max(1.0),
            (self.height as f32 - pad * 2.0).max(1.0),
        )
    }

    fn put(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        self.pixels[i..i + 4].copy_from_slice(&color_bytes(color));
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x + w).ceil() as i32;
        let y1 = (y + h).ceil() as i32;
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.put(xx, yy, color);
            }
        }
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), color: Color, thickness: f32) {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        let radius = (thickness / 2.0).max(0.5);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.disk(a.0 + dx * t, a.1 + dy * t, radius, color);
        }
    }

    fn disk(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        let r = radius.ceil() as i32;
        let rr = radius * radius;
        for y in -r..=r {
            for x in -r..=r {
                if (x * x + y * y) as f32 <= rr {
                    self.put(cx as i32 + x, cy as i32 + y, color);
                }
            }
        }
    }

    fn pie_slice(&mut self, cx: f32, cy: f32, radius: f32, start: f32, end: f32, color: Color) {
        let r = radius.ceil() as i32;
        for y in -r..=r {
            for x in -r..=r {
                let dx = x as f32;
                let dy = y as f32;
                if dx * dx + dy * dy > radius * radius {
                    continue;
                }
                let mut angle = dy.atan2(dx);
                if angle < start {
                    angle += std::f32::consts::TAU;
                }
                let mut end_n = end;
                if end_n < start {
                    end_n += std::f32::consts::TAU;
                }
                if angle >= start && angle <= end_n {
                    self.put(cx as i32 + x, cy as i32 + y, color);
                }
            }
        }
    }

    fn grid(&mut self, plot: (f32, f32, f32, f32), color: Color) {
        for i in 0..=4 {
            let y = plot.1 + plot.3 * (i as f32) / 4.0;
            self.line(
                (plot.0, y),
                (plot.0 + plot.2, y),
                color.with_alpha(0.45),
                1.0,
            );
        }
    }
}

fn color_bytes(color: Color) -> [u8; 4] {
    color.to_rgba8()
}
