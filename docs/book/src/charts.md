# Charts

Charts turn a series of numbers into a line, bar or pie drawing. Use a line chart for change over time, a bar chart to compare groups, and a pie chart for parts of a whole. Charts label their axes, mark zero, add a legend for several series, and show exact values under the pointer.

## Smallest example

```rust,ignore
{{#include ../../../examples/dashboard.rs:chart}}
```

![Charts with labelled axes, a legend and values under the pointer](images/charts.png)

`line_chart` and `bar_chart` take one or more `ChartSeries` values. `pie_chart` uses the first series.

## Options

| Function | Draws |
| --- | --- |
| `line_chart(series)` | Connected points |
| `bar_chart(series)` | Grouped vertical bars |
| `pie_chart(series)` | Slices for the first series |
| `.series(signal)` | Replaces the data from a signal |
| `.labels(names)` | Names each position or pie slice. Accepts a `Vec<String>`, a signal or a closure |
| `.format_label(\|i\| ...)` | Computes the name of each zero-based position |
| `.format_value(\|v\| ...)` | Formats values on the axis and under the pointer |
| `.format_tick(\|v\| ...)` | Formats values on the axis only |
| `.axes(false)` | Hides axis labels |
| `.zero_line(false)` | Hides the emphasized line at zero |
| `.include_zero(true)` | Extends a line chart's axis to include zero |
| `.legend(show)` | Shows or hides the legend |
| `.tooltip(false)` | Hides the readout under the pointer |
| `.hovered(signal)` | Writes the position under the pointer to a `Signal<Option<usize>>` |
| `ChartSeries::color` | Overrides the default color |

The default size is 360 by 220 logical pixels. Set `.size` to change it. These options come from the `ChartExt` trait, which is in the prelude.

### Axes and the zero line

The vertical axis picks round tick values that cover the data. By default it shortens large numbers, such as `15k`. The horizontal axis shows your labels, or numbers positions from 1, and skips labels that would overlap. To chart dates, pass one formatted date per value.

A stronger line marks zero whenever the axis includes it. A line chart whose values are all well above zero fits the axis to the data. Call `.include_zero(true)` to start from zero.

### Legend

The legend appears above the plot for two or more series, and for pie charts with labels. It wraps onto up to three rows.

### Values under the pointer

Pointing at a line or bar chart picks the nearest position and lists every series there. Pointing at a pie slice shows its value and share. By default the readout shows the exact stored value.

Add `.focusable(true)` to let keyboard users inspect the same values with the Left and Right arrows, Home and End. Escape clears the readout. Screen readers receive the readout as the chart's value.

### Themes

Charts take their background, text and series colors from the active [theme](themes.md) and redraw as soon as it changes. The first series uses the accent color. A color set with `ChartSeries::color` stays fixed in every theme.

## Realistic example

Run `cargo run --example charts`. The main chart compares two years of profit, including months with a loss:

```rust,ignore
{{#include ../../../examples/charts.rs:axes}}
```

For long series, compute labels on demand:

```rust,ignore
{{#include ../../../examples/charts.rs:daily}}
```

## Platform differences and limitations

Charts work the same on Windows, macOS and Linux. They rasterize lines, bars and slices on the CPU and draw text over that texture.

- Positions are evenly spaced, and values with the same index line up across series.
- `NaN` and infinite values leave a gap.
- Bar charts start at zero and do not draw negative values.
- Values are `f32`, which holds about seven significant digits.

## Common mistakes

- Passing an empty series. The chart then draws only its background and grid.
- Expecting the pie chart to combine several series. Only the first series is used.
- Passing `&str` items to `.labels`. Convert them to `String`.
- Long formatted values crowding the axis. Give `.format_tick` a shorter form.

## See also

- API reference: `Chart`, `ChartExt`, `ChartSeries`, `ChartKind`
- [Tables](tables.md)
- [Themes](themes.md)
- [`examples/charts.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/charts.rs)
- [`examples/dashboard.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/dashboard.rs)
