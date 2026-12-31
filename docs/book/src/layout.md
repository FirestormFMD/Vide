# Layout

Layout containers decide where each widget goes and how large it is. Vide uses flexbox for rows and columns and CSS grid for two-dimensional arrangements.

## Rows and columns

```rust,ignore
{{#include ../../../examples/layout.rs:row}}
```

`spacer()` takes up the free space and pushes its neighbors apart.

## A full layout

```rust,ignore
{{#include ../../../examples/layout.rs:shell}}
```

![A sidebar beside a header, a banner and a grid of tiles](images/layout.png)

The root widget fills the window unless you give it a size. For layouts that change with the window width, see [Styling and themes](themes.md).

## Sizing

| Call | Meaning |
| --- | --- |
| `.width(200)` | 200 logical pixels |
| `.width(percent(50.0))` | Half of the parent |
| `.width(Length::Fill)` or `.grow(1)` | Take the remaining space |
| `.fill()` | Fill in both directions |
| `.min_width(100)`, `.max_width(400)` | Limits |
| `.aspect_ratio(1.5)` | Keep width 1.5 times height |

Without a size, a widget fits its content. `height` has the same options.

## Spacing and alignment

- `padding` is space inside the edges and `margin` is space outside. Both take a number or `Insets`, such as `Insets::xy(16.0, 8.0)`.
- `gap` is the space between children.
- `align` places children across the container: horizontally in a column, vertically in a row. The default stretches them.
- `justify` spreads children along the container, for example `Justify::SpaceBetween`.
- `center()` centers both ways. `align_self` overrides alignment for one child.
- `wrap(true)` lets children flow onto more lines.

## Grids

```rust,ignore
{{#include ../../../examples/layout.rs:grid}}
```

`auto_columns(140)` fits as many columns as the width allows. For fixed tracks use `.columns([Track::Px(200.0), Track::Fr(1.0)])`, where `Fr` is a share of the remaining space. Children can use `column_span`, `row_span` and `cell(column, row)`.

## Stacks and free placement

`stack` layers children on top of each other.

```rust,ignore
{{#include ../../../examples/layout.rs:stack}}
```

`.absolute((x, y))` takes a child out of the flow and pins it at an offset inside its parent. `.offset((x, y))` shifts a widget visually and leaves the layout alone.

## Platform differences and limitations

- Layout is identical on every platform.
- Right-to-left layout is not available yet. `clip()` hides overflow. Scrolling uses [`scroll_view`](controls.md), and breakpoints are described in [Styling and themes](themes.md).

## Common mistakes

- **Truncated text pushes siblings out**: add `.grow(1).min_width(0)` to the text.
- **A button does not stretch**: buttons keep their natural width. Use `.width(Length::Fill)`.
- **Content is cut off at the bottom**: wrap the overflow in `scroll_view`, or enlarge the window.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Element`, `Length`, `Align`, `Justify` and `Track`.
- [Widgets and handles](widgets.md)
- [`examples/layout.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/layout.rs)
