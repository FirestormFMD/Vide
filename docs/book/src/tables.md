# Tables

Use a table when the same fields repeat across many rows. `table` shows rows of strings. `data_table` shows rows of your own type and adds sorting by value, aligned numbers and custom cells. Both draw a header, scroll the body, sort when a header is clicked, and keep one selected row.

## Smallest example

```rust,ignore
{{#include ../../../examples/dashboard.rs:table}}
table(
    rows,
    vec![TableColumn::new("Name"), TableColumn::new("Age")],
    selected,
)
```

`rows` is a `Signal<Vec<Vec<String>>>`. Each inner vector is one row, in the same order as the columns. `selected` is a `Signal<Option<usize>>` that holds the index of the selected row in `rows`. Sorting moves the rows on screen and leaves that index alone, so the same row stays selected.

Run `cargo run --example dashboard`.

## Options

| Item | Meaning |
| --- | --- |
| `TableColumn::new(title)` | A column that shares leftover width |
| `.width(pixels)` | A fixed width |
| Header click | Sorts that column; a second click reverses the order |
| Row click, Up, Down, Page Up, Page Down, Home, End | Changes the selection |
| Wheel or dragging the scrollbar | Scrolls the body |

In `table`, plain numbers such as `12.5` sort as numbers and come before text. Other cells sort without regard to case.

## Tables over your own data

`data_table` takes a `Signal` or `Memo` holding a `Vec` of any type, and one `DataColumn` per column. Each column reads its value from a row with a closure.

```rust,ignore
{{#include ../../../examples/data_table.rs:table}}
```

### Sorting by value

`DataColumn::new` sorts by its text. When the text is a formatted date or quantity, give the real value to `sort_by_key`. `sort_by` takes a comparison of two rows, and `sortable(false)` turns sorting off for a column.

```rust,ignore
{{#include ../../../examples/data_table.rs:sort}}
```

### Numbers

`DataColumn::number` aligns numbers on the right, gives every digit the same width and sorts by value. `format` changes how a number is written and keeps the numeric order.

```rust,ignore
{{#include ../../../examples/data_table.rs:number}}
```

Any column can use `.align(TextAlign::End)` or `.align(TextAlign::Center)`, and `.tabular_numbers(true)` for equal-width digits.

### Icons and other widgets in cells

`cell` builds the content of a cell from any widgets. The column's text is still used for sorting.

```rust,ignore
{{#include ../../../examples/data_table.rs:cell}}
```

Cells are built when their row scrolls into view and again when the rows or the sort order change. Keep state that must last in your own signals. For colored numbers, call `.tabular_numbers(true)` on the text inside the cell.

### Selection, sorting and filtering

| Method | Meaning |
| --- | --- |
| `.selection(signal)` | Selects by index in the rows |
| `.selection_by_key(key, signal)` | Selects by an id, which survives filtering and reloading |
| `.sort(signal)` | Reads and sets the sort order through a `Signal<Option<TableSort>>` |
| `.row_height(pixels)` | Height of every row, 32 by default |
| `.label(name)` | Accessible name of the table |
| `DataColumn::grow(share)` | Share of leftover width, 1 by default |

Without a selection method, rows cannot be selected. To filter, pass a memo:

```rust,ignore
{{#include ../../../examples/data_table.rs:filter}}
```

## Realistic example

Run `cargo run --example data_table` for a ledger of 10,000 entries. Click **Amount** to sort, select a row, then sort by **Date** and type in the filter. The status line keeps showing the same entry.

## Platform differences and limitations

Tables look the same on Windows, macOS and Linux.

- Only rows near the visible area are built, so hundreds of thousands of rows open quickly. Screen readers see only those rows.
- Every row has the same height. Text that does not fit ends with an ellipsis.
- Sorting runs on the UI thread. With hundreds of thousands of rows it can take a noticeable moment. `sort_by_key` with a number is cheaper than sorting text.
- Equal-width digits need a font that has them. The bundled Inter font does.

## Common mistakes

- **A table inside a `scroll_view` grows very tall or shows a gap.** Put the table in a container with a fixed height or `grow(1)` and let the table scroll itself.
- **The compiler asks for a type on a column closure.** Annotate the first closure of each column, as in `|e: &Entry| e.name.clone()`.
- **The selection jumps to another row after filtering.** Use `selection_by_key`.
- **A test cannot find a row far down the table.** Scroll to it first, for example by clicking a row and pressing End.
- Giving the table and a cell the same accessibility label. Tests then cannot tell them apart.
- Passing rows to `table` whose length does not match the column list. Missing cells render empty.

## See also

- API reference: run `cargo doc -p vide --open` and look at `table`, `data_table`, `DataColumn` and `DataTable`.
- [Charts](charts.md)
- [Built-in widgets](controls.md)
- [`examples/dashboard.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/dashboard.rs)
- [`examples/data_table.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/data_table.rs)
