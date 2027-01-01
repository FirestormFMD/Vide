# Tables

Use a table when the same fields repeat across many rows. `table` draws a header, scrolls the body, sorts when a header is clicked, and keeps one selected row.

## Smallest example

```rust,ignore
{{#include ../../../examples/dashboard.rs:table}}
table(
    rows,
    vec![TableColumn::new("Name"), TableColumn::new("Age")],
    selected,
)
```

`rows` is a `Signal<Vec<Vec<String>>>`. Each inner vector is one row, in the same order as the columns. `selected` is a `Signal<Option<usize>>` that holds the selected row in the current sort order.

Run `cargo run --example dashboard`.

## Options

| Item | Meaning |
| --- | --- |
| `TableColumn::new(title)` | A column that shares leftover width |
| `.width(pixels)` | A preferred width |
| Header click | Sorts that column; a second click reverses the order |
| Row click, Up, Down, Home, End | Changes the selection |

Numbers sort as numbers. Other cells sort without regard to case.

## Realistic example

The dashboard example puts a people table beside a chart. Click **Name** or **Age** to sort, then click a row to select it.

## Platform differences and limitations

Tables look the same on Windows, macOS and Linux. Very large tables still mount every row; put a filtered subset in the signal when a list would be huge.

## Common mistakes

- Giving the table and a cell the same accessibility label. Tests then cannot tell them apart.
- Passing rows whose length does not match the column list. Missing cells render empty.

## See also

- [Charts](charts.md)
- [Built-in widgets](controls.md)
- [`examples/dashboard.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/dashboard.rs)
