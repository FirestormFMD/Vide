# 0014. Virtualized tables and typed columns

Status: Accepted, 2027-01-01

## Context

The first table built every row, which made a few thousand rows slow to open. It compared formatted text, held only strings, and remembered the selection as a position in the sorted view. `TableColumn` has public fields and is `PartialEq`, so closures do not fit in it.

## Decision

- Tables build only the rows near the visible area. Rows share one fixed height, so finding the visible rows takes constant time.
- Core layout clamps lengths at 100,000 pixels. Longer tables map that range onto their real length and apply wheel movement in real pixels.
- `table` keeps its signature and runs on the same engine. Its selection is the index in `rows`.
- `data_table` is a separate builder over rows of any type. Columns read rows through closures, and sorting reorders an index without copying rows.
- Tables inside HTML documents keep building every row, so long text still wraps.

## Consequences

- Opening and scrolling cost about the same at any row count. Sorting is proportional to the row count and runs on the UI thread.
- A table needs a bounded height. Rows cannot grow to fit wrapped text.
- Assistive technology sees only the mounted rows.
