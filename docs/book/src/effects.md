# Visual effects

Vide draws effects from a few building blocks: `Shadow`, group opacity, content blur, backdrop blur and optional classic bevels. Combine them to make the look you want. Dark, Light and OLED stay flat unless you ask for an effect. Win 7, Win XP and Pixel add a bevel to filled controls.

## Smallest example

```rust,ignore
column()
    .padding(16)
    .radius(12)
    .background(theme.colors.surface)
    .shadow(Shadow::drop(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.4)))
```

The rectangle on a `Shadow` is replaced by the widget's bounds when the effect is painted.

## Options

| Method | Effect |
| --- | --- |
| `.shadow(shadow)` | One drop or inset shadow |
| `.effect(shadow)` | Adds another shadow to the widget |
| `.opacity(value)` | Fades the widget and its descendants as one group |
| `.blur(radius)` | Blurs the widget and its descendants |
| `.backdrop_blur(radius)` | Blurs what is already behind the widget |
| `.bevel(Bevel::Raised)` | Light top and left, dark bottom and right |
| `.bevel(Bevel::Sunken)` | The inverse, used for fields and pressed buttons |

`Shadow` has `offset`, `blur`, `spread` and `inset()`, matching CSS `box-shadow`. A glow is a shadow with no offset and a wide blur. An inner shadow sets `inset()`.

A translucent fill plus `.backdrop_blur` is the glass building block. The blur is clipped to the widget's rounded rectangle.

A `Canvas` can draw the same pieces with `shadow` and `layer`. Draw outer shadows before the fill and inset shadows after it.

```rust,ignore
canvas.layer(
    Layer::new(card).radius(12.0).backdrop_blur(20.0),
    |canvas| {
        canvas.quad(Quad::new(card, surface.with_alpha(0.45)).radius(12.0));
    },
);
```

## Themes

| Theme | Default control look |
| --- | --- |
| Dark, Light, OLED | Flat |
| Win 7, Win XP, Pixel | Bevel |

Text fields use a sunken bevel on the classic themes. Pressing a raised control inverts the bevel.

## Realistic example

```rust,ignore
{{#include ../../../examples/effects.rs:effects}}
```

![The effects gallery with shadows, blur, glass and bevel swatches](images/effects.png)

Run `cargo run --example effects` and switch themes. The studio example uses the same building blocks on cards, and draws its own window frame.

![The studio shell with a custom frame, menus, a toolbar and project cards](images/studio.png)

## Platform differences and limitations

- Effects look the same on Windows, macOS and Linux.
- Arbitrary CSS filter stacks, rotation and free-form paths are not supported.
- A widget paints one primary `.shadow` plus any extra `.effect` shadows. Bound shadow values update in place.
- Nested clips deeper than four levels still clip ordinary drawing; layer compositing applies the nearest four.

## Common mistakes

- Drawing an outer shadow after the fill on a `Canvas`. The shadow then covers the shape instead of sitting behind it.
- Expecting `.blur` to change layout. Effects paint outside or inside the existing bounds.
- Hard-coding a bevel on every control. Classic themes already apply one to filled widgets.
- Using a per-shape opacity when overlapping children should fade together. Set `.opacity` on the parent instead.

## See also

- [Styling and themes](themes.md)
- [Drawing shapes](drawing.md)
- [`examples/effects.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/effects.rs)
- [`examples/studio.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/studio.rs)
