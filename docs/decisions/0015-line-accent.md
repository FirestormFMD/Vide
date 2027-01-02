# 0015. Optional line accent in themes

Status: Accepted, 2027-01-01

## Context

A bright accent such as yellow works as a button fill behind dark text but is hard to see as a thin line on a light background. One `accent` color served both.

## Decision

- `Colors` gains `line_accent: Option<Color>`. `Colors::indicator()` returns it, or `accent` when it is `None`.
- Every built-in theme leaves it `None`, so existing themes look the same and changing `accent` alone still recolors everything.
- Sliders, progress bars, switches, checkboxes, radios, focused field borders, splitters, row selection tints, the outline of selected buttons and tabs, and the first default chart color use the indicator.
- Filled buttons, including selected tabs, keep `accent` and `on_accent`. `focus` and `selection` remain separate tokens.

## Consequences

- A struct literal that lists every `Colors` field needs the new field. Code that starts from a built-in theme is unaffected.
- New widgets should choose between `accent` and `indicator()` by whether they draw a fill or a thin mark.
