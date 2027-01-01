# Text

Vide lays out and draws text on a [`Canvas`](drawing.md). It handles wrapping, alignment, mixed styles, right-to-left scripts and color emoji. The Inter font is built in, so your text looks the same on every system.

## A first line of text

```rust,ignore
{{#include ../../../examples/hello_canvas.rs:all}}
```

![A rounded teal card with the text "Hello, Vide"](images/hello_canvas.png)

`text_centered` places one line in the middle of a rectangle. `canvas.text` places the top-left corner of the text at a point and returns the size it used:

```rust,ignore
{{#include ../../../examples/text.rs:simple}}
```

## Options

### Style

```rust,ignore
{{#include ../../../examples/text.rs:style}}
```

| Method | What it does | Default |
| --- | --- | --- |
| `size` | Font size in logical pixels | 14 |
| `weight`, `bold` | Thickness from 100 to 900 | 400 |
| `color` | Text color | White |
| `family` | Font family | Built-in Inter |
| `italic` | Slanted text | Off |
| `line_height` | Line spacing as a multiple of the font size | 1.4 |
| `letter_spacing` | Extra space between letters | 0 |
| `underline`, `strikethrough` | Decorations | Off |

### Wrapping, alignment and truncation

Pass `TextOptions` to `canvas.text_with`:

```rust,ignore
{{#include ../../../examples/text.rs:wrap}}
```

```rust,ignore
{{#include ../../../examples/text.rs:align}}
```

```rust,ignore
{{#include ../../../examples/text.rs:truncate}}
```

`TextAlign::Start` and `TextAlign::End` follow the writing direction. `max_lines` ends cut-off text with an ellipsis. `tabular_numbers(true)` gives every digit the same width. To learn the size of text before drawing it, call `canvas.measure`.

### Mixed styles

Build a `RichText` from spans that each have their own style:

```rust,ignore
{{#include ../../../examples/text.rs:rich}}
```

### Fonts

`FontFamily::SystemUi`, `SansSerif`, `Serif` and `Monospace` pick fonts from the operating system. `FontFamily::named("Georgia")` picks one by name. To ship your own font, pass its bytes to `App::font`, for example `app.font(&include_bytes!("MyFont.ttf")[..])`, and select it by its family name.

## A realistic example

`cargo run --example text` puts these options together:

![Text in several sizes and weights, mixed styles, an ellipsis and centered text](images/text.png)

See [`examples/text.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/text.rs) for the full source.

## Platform differences and limitations

- The built-in font covers Latin, Greek and Cyrillic. Other scripts and emoji come from fonts installed on the system, so they look different on each platform.
- On Linux, system fonts are found through fontconfig. Without it, only built-in and added fonts are available.
- Italics and bold are synthesized when a font has no such style.
- Font sizes above 400 physical pixels are reduced to that limit.
- Line breaking for Thai, Lao, Khmer and Burmese is limited.
- Chinese and Japanese wrap between characters. Dictionary word breaks are not enabled yet, and laying out that text currently prints an ICU4X segmentation error to standard error. The glyphs still draw when a system font covers them.
- Text fields and text areas support selection, clipboard shortcuts and IME composition. Canvas text is not editable.

## Common mistakes

- **Text is invisible**: canvas text defaults to the current theme color. Set `color` when the background does not contrast with it.
- **Centered text is not centered**: alignment needs a `max_width` to align within.
- **A custom font is ignored**: use the family name stored in the font, which can differ from the file name.
- **`invalid font`**: `App::font` accepts TrueType and OpenType data (`.ttf`, `.otf`, `.ttc`).

## See also

- API reference: run `cargo doc -p vide --open` and look at `TextStyle`, `TextOptions`, `RichText` and `FontFamily`.
- [Drawing shapes](drawing.md)
- [Platform differences](platforms.md)
