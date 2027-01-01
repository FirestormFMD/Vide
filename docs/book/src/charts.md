# Charts

Charts turn a series of numbers into a line, bar or pie drawing. Vide paints the chart into a texture so lines and slices stay sharp when the window scales.

## Smallest example

```rust,ignore
{{#include ../../../examples/dashboard.rs:chart}}
```

`line_chart` and `bar_chart` take one or more `ChartSeries` values. `pie_chart` uses the first series.

## Options

| Function | Draws |
| --- | --- |
| `line_chart(series)` | Connected points |
| `bar_chart(series)` | Grouped vertical bars |
| `pie_chart(series)` | Slices for the first series |
| `.series(signal)` | Replaces the data from a signal |
| `ChartSeries::color` | Overrides the default color |

The default size is 360 by 220 logical pixels. Set `.size` to change it.

## Realistic example

Run `cargo run --example dashboard`. The right column shows visits as a line and sales as bars.

## Platform differences and limitations

Charts rasterize on the CPU and upload a texture, so they work on every supported GPU. They do not yet draw axis labels or a legend.

## Common mistakes

- Passing an empty series. The chart then draws only its background and grid.
- Expecting the pie chart to combine several series. Only the first series is used.

## See also

- [Tables](tables.md)
- [`examples/dashboard.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/dashboard.rs)
